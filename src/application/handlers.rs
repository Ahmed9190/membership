use crate::application::commands::*;
use crate::domain::repository::SubscriptionRepository;
use crate::domain::subscription::{Subscription, SubscriptionEvent};
use chrono::Utc;
use deadpool_lapin::Pool;
use lapin::BasicProperties;
use lapin::options::BasicPublishOptions;
use redis::AsyncCommands;
use std::sync::Arc;
use uuid::Uuid;

pub struct CommandHandler<R: SubscriptionRepository> {
    repository: Arc<R>,
    redis_client: Option<redis::Client>,
    rabbit_pool: Option<Pool>,
}

impl<R: SubscriptionRepository> CommandHandler<R> {
    pub fn new(
        repository: Arc<R>,
        redis_client: Option<redis::Client>,
        rabbit_pool: Option<Pool>,
    ) -> Self {
        Self {
            repository,
            redis_client,
            rabbit_pool,
        }
    }

    // --- Helper Methods ---

    async fn get_subscription(&self, id: Uuid) -> Result<Option<Subscription>, String> {
        // 1. Try Cache
        if let Some(client) = &self.redis_client {
            if let Ok(mut con) = client.get_multiplexed_async_connection().await {
                let key = format!("subscription:{}", id);
                let cached: Result<String, _> = con.get(&key).await;
                if let Ok(json) = cached {
                    if let Ok(sub) = serde_json::from_str::<Subscription>(&json) {
                        return Ok(Some(sub));
                    }
                }
            }
        }

        // 2. Try DB
        let sub = self
            .repository
            .find_by_id(id)
            .await
            .map_err(|e| e.to_string())?;

        // 3. Populate Cache
        if let (Some(client), Some(s)) = (&self.redis_client, &sub) {
            if let Ok(mut con) = client.get_multiplexed_async_connection().await {
                let key = format!("subscription:{}", id);
                let _ = con
                    .set_ex::<_, _, String>(key, serde_json::to_string(s).unwrap(), 60)
                    .await;
            }
        }

        Ok(sub)
    }

    async fn publish_events(&self, events: &[SubscriptionEvent]) {
        if let Some(pool) = &self.rabbit_pool {
            if let Ok(conn) = pool.get().await {
                if let Ok(channel) = conn.create_channel().await {
                    for event in events {
                        let payload = serde_json::to_vec(event).unwrap_or_default();
                        let _ = channel
                            .basic_publish(
                                "",
                                "subscription_events",
                                BasicPublishOptions::default(),
                                &payload,
                                BasicProperties::default(),
                            )
                            .await;
                    }
                }
            }
        }
    }

    async fn invalidate_cache(&self, id: Uuid) {
        if let Some(client) = &self.redis_client {
            if let Ok(mut con) = client.get_multiplexed_async_connection().await {
                let key = format!("subscription:{}", id);
                let _ = con.del::<_, ()>(key).await;
            }
        }
    }

    // --- Handlers ---

    pub async fn handle_freeze(&self, command: FreezeSubscriptionCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.freeze(command.actor_id, command.reason)?;

        if let Some(slot) = sub.slot_index {
            let mut subsequent_subs = self
                .repository
                .find_by_queue_and_slot_gt(sub.queue_id, slot)
                .await
                .map_err(|e| e.to_string())?;

            for s in &mut subsequent_subs {
                if let Some(idx) = s.slot_index {
                    s.slot_index = Some(idx - 1);
                    s.version += 1;
                    s.last_modified_at = Utc::now();
                    self.invalidate_cache(s.id).await;
                }
            }

            if !subsequent_subs.is_empty() {
                self.repository
                    .update_batch(&subsequent_subs)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_unfreeze(
        &self,
        command: UnfreezeSubscriptionCommand,
    ) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let reinsert_slot = if command.policy == "original" {
            sub.original_slot_before_freeze.unwrap_or(1)
        } else if command.policy == "end" {
            1
        } else {
            1
        };

        let mut subs_to_shift = self
            .repository
            .find_by_queue_and_slot_gt(sub.queue_id, reinsert_slot - 1)
            .await
            .map_err(|e| e.to_string())?;

        for s in &mut subs_to_shift {
            if let Some(idx) = s.slot_index {
                s.slot_index = Some(idx + 1);
                s.version += 1;
                s.last_modified_at = Utc::now();
                self.invalidate_cache(s.id).await;
            }
        }

        if !subs_to_shift.is_empty() {
            self.repository
                .update_batch(&subs_to_shift)
                .await
                .map_err(|e| e.to_string())?;
        }

        let events = sub.unfreeze(command.actor_id, reinsert_slot)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }

        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_transfer_ownership(
        &self,
        command: TransferOwnershipCommand,
    ) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        if sub.owner_id != command.from_owner_id {
            return Err("Authentication failed: NOT_OWNER".to_string());
        }

        let init_events = sub.initiate_transfer(command.to_owner_id, false)?;

        let new_queue_id = if command.preserve_slot {
            sub.queue_id
        } else {
            Uuid::new_v4()
        };

        let new_slot = if command.preserve_slot && new_queue_id == sub.queue_id {
            sub.slot_index.unwrap_or(1)
        } else {
            1
        };

        let complete_events = sub.complete_transfer(command.to_owner_id, new_queue_id, new_slot)?;

        let mut all_events = init_events;
        all_events.extend(complete_events);

        let mut sub = sub;
        for event in &all_events {
            sub.apply(event);
        }

        self.repository
            .save(&sub, &all_events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&all_events).await;

        Ok(())
    }

    pub async fn handle_cancel(&self, command: CancelSubscriptionCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.cancel(command.actor_id, command.reason, command.immediate)?;

        if let Some(slot) = sub.slot_index {
            let mut subsequent_subs = self
                .repository
                .find_by_queue_and_slot_gt(sub.queue_id, slot)
                .await
                .map_err(|e| e.to_string())?;

            for s in &mut subsequent_subs {
                if let Some(idx) = s.slot_index {
                    s.slot_index = Some(idx - 1);
                    s.version += 1;
                    s.last_modified_at = Utc::now();
                    self.invalidate_cache(s.id).await;
                }
            }

            if !subsequent_subs.is_empty() {
                self.repository
                    .update_batch(&subsequent_subs)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_suspend(&self, command: SuspendSubscriptionCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.suspend(command.reason)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_reactivate(
        &self,
        command: ReactivateSubscriptionCommand,
    ) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.reactivate(command.actor_id)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_change_plan(&self, command: ChangePlanCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.change_plan(command.new_plan_id)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_apply_credit(&self, command: ApplyCreditCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.apply_credit(command.amount_cents, command.reason)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_issue_refund(&self, command: IssueRefundCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.issue_refund(command.amount_cents, command.reason)?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_convert_trial(&self, command: ConvertTrialCommand) -> Result<(), String> {
        let sub = self
            .get_subscription(command.subscription_id)
            .await?
            .ok_or("Subscription not found")?;

        let events = sub.convert_trial()?;

        let mut sub = sub;
        for event in &events {
            sub.apply(event);
        }
        self.repository
            .save(&sub, &events)
            .await
            .map_err(|e| e.to_string())?;

        self.invalidate_cache(sub.id).await;
        self.publish_events(&events).await;

        Ok(())
    }

    pub async fn handle_bulk_freeze(
        &self,
        command: BulkFreezeCommand,
    ) -> Result<Vec<Result<(), String>>, String> {
        let mut results = Vec::new();
        for id in command.subscription_ids {
            let res = self
                .handle_freeze(FreezeSubscriptionCommand {
                    subscription_id: id,
                    actor_id: command.actor_id,
                    reason: command.reason.clone(),
                })
                .await;
            results.push(res);
        }
        Ok(results)
    }

    pub async fn handle_bulk_unfreeze(
        &self,
        command: BulkUnfreezeCommand,
    ) -> Result<Vec<Result<(), String>>, String> {
        let mut results = Vec::new();
        for id in command.subscription_ids {
            let res = self
                .handle_unfreeze(UnfreezeSubscriptionCommand {
                    subscription_id: id,
                    actor_id: command.actor_id,
                    policy: command.policy.clone(),
                })
                .await;
            results.push(res);
        }
        Ok(results)
    }

    pub async fn handle_bulk_transfer(
        &self,
        command: BulkTransferCommand,
    ) -> Result<Vec<Result<(), String>>, String> {
        let mut results = Vec::new();
        for id in command.subscription_ids {
            let res = self
                .handle_transfer_ownership(TransferOwnershipCommand {
                    subscription_id: id,
                    from_owner_id: command.from_owner_id,
                    to_owner_id: command.to_owner_id,
                    preserve_slot: false,
                    correlation_id: Uuid::new_v4(),
                })
                .await;
            results.push(res);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::subscription::SubscriptionStatus;
    use async_trait::async_trait;
    use chrono::Duration;
    use std::collections::HashMap;
    use tokio::sync::Mutex;

    struct MockRepository {
        subs: Mutex<HashMap<Uuid, Subscription>>,
    }

    impl MockRepository {
        fn new() -> Self {
            Self {
                subs: Mutex::new(HashMap::new()),
            }
        }
    }

    #[async_trait]
    impl SubscriptionRepository for MockRepository {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<Subscription>, anyhow::Error> {
            let subs = self.subs.lock().await;
            Ok(subs.get(&id).cloned())
        }
        async fn save(
            &self,
            subscription: &Subscription,
            _events: &[SubscriptionEvent],
        ) -> Result<(), anyhow::Error> {
            let mut subs = self.subs.lock().await;
            subs.insert(subscription.id, subscription.clone());
            Ok(())
        }
        async fn find_by_queue_and_slot_gt(
            &self,
            _queue_id: Uuid,
            _slot: i32,
        ) -> Result<Vec<Subscription>, anyhow::Error> {
            Ok(vec![])
        }
        async fn update_batch(&self, _subscriptions: &[Subscription]) -> Result<(), anyhow::Error> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_handle_freeze_success() {
        let repo = Arc::new(MockRepository::new());
        // Pass None for Redis/Rabbit
        let handler = CommandHandler::new(repo.clone(), None, None);

        let sub_id = Uuid::new_v4();
        let sub = Subscription::new(
            sub_id,
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Duration::days(30),
            Some(10),
        );
        repo.save(&sub, &[]).await.unwrap();

        let command = FreezeSubscriptionCommand {
            subscription_id: sub_id,
            actor_id: Uuid::new_v4(),
            reason: "test".to_string(),
        };

        let result = handler.handle_freeze(command).await;
        assert!(result.is_ok());

        let frozen = repo.find_by_id(sub_id).await.unwrap().unwrap();
        assert_eq!(frozen.status, SubscriptionStatus::Frozen);
    }

    #[tokio::test]
    async fn test_handle_cancel_success() {
        let repo = Arc::new(MockRepository::new());
        let handler = CommandHandler::new(repo.clone(), None, None);

        let sub_id = Uuid::new_v4();
        let sub = Subscription::new(
            sub_id,
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Duration::days(30),
            Some(10),
        );
        repo.save(&sub, &[]).await.unwrap();

        let command = CancelSubscriptionCommand {
            subscription_id: sub_id,
            actor_id: Uuid::new_v4(),
            reason: "test".to_string(),
            immediate: true,
        };

        let result = handler.handle_cancel(command).await;
        assert!(result.is_ok());

        let cancelled = repo.find_by_id(sub_id).await.unwrap().unwrap();
        assert_eq!(cancelled.status, SubscriptionStatus::Cancelled);
    }

    #[tokio::test]
    async fn test_handle_suspend_success() {
        let repo = Arc::new(MockRepository::new());
        let handler = CommandHandler::new(repo.clone(), None, None);

        let sub_id = Uuid::new_v4();
        let sub = Subscription::new(
            sub_id,
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Duration::days(30),
            Some(10),
        );
        repo.save(&sub, &[]).await.unwrap();

        let command = SuspendSubscriptionCommand {
            subscription_id: sub_id,
            reason: "payment failed".to_string(),
        };

        let result = handler.handle_suspend(command).await;
        assert!(result.is_ok());

        let suspended = repo.find_by_id(sub_id).await.unwrap().unwrap();
        assert_eq!(suspended.status, SubscriptionStatus::Suspended);
    }
}
