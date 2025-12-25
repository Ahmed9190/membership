use sqlx::Postgres;
use sqlx::Pool;
use uuid::Uuid;
use crate::commands::{FreezeSubscription, UnfreezeSubscription};
use crate::entities::{Subscription, SubscriptionStatus};

pub trait CommandHandler<C> {
    type Output;
    fn handle(&self, command: C, pool: &Pool<Postgres>) -> impl std::future::Future<Output = Result<Self::Output, sqlx::Error>> + Send;
}

pub struct FreezeSubscriptionHandler;

impl CommandHandler<FreezeSubscription> for FreezeSubscriptionHandler {
    type Output = ();

    async fn handle(&self, command: FreezeSubscription, pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
        let mut tx = pool.begin().await?;

        // 1. Lock and Get Subscription
        let sub_opt: Option<Subscription> = sqlx::query_as(
            "SELECT * FROM subscriptions WHERE id = $1 FOR UPDATE"
        )
        .bind(command.subscription_id)
        .fetch_optional(&mut *tx)
        .await?;

        let sub = match sub_opt {
            Some(s) => s,
            None => return Err(sqlx::Error::RowNotFound),
        };

        // 2. Validate
        if sub.status != SubscriptionStatus::Active {
             return Err(sqlx::Error::Protocol(format!("Subscription {} is not active", sub.id).into()));
        }

        // Permission check
        if sub.owner_id != command.actor_id {
             return Err(sqlx::Error::Protocol("Permission denied".into()));
        }

        let queue_id = sub.queue_id;
        let current_slot = sub.slot_index.ok_or(sqlx::Error::Protocol("Active subscription has no slot".into()))?;

        // 3. Find affected subscriptions (Slots to shift)
        #[derive(sqlx::FromRow)]
        struct AffectedSub { id: Uuid, slot_index: Option<i32> }
        
        let affected_rows: Vec<AffectedSub> = sqlx::query_as(
            "SELECT id, slot_index FROM subscriptions WHERE queue_id = $1 AND slot_index > $2 FOR UPDATE"
        )
        .bind(queue_id)
        .bind(current_slot)
        .fetch_all(&mut *tx)
        .await?;

        // 4. Update Subscription Status
        let new_version = sub.version + 1;
        sqlx::query(
            "UPDATE subscriptions SET status = $1, version = $2, slot_index = NULL WHERE id = $3"
        )
        .bind(SubscriptionStatus::Frozen)
        .bind(new_version)
        .bind(sub.id)
        .execute(&mut *tx)
        .await?;

        // 5. Shift Slots
        if !affected_rows.is_empty() {
            sqlx::query(
                "UPDATE subscriptions SET slot_index = slot_index - 1 WHERE queue_id = $1 AND slot_index > $2"
            )
            .bind(queue_id)
            .bind(current_slot)
            .execute(&mut *tx)
            .await?;
        }

        // 6. Create SubscriptionFrozen Event
        let event_id_frozen = Uuid::new_v4();
        let occurred_at = chrono::Utc::now();
        let frozen_event_data = serde_json::json!({
            "frozen_at": occurred_at,
            "frozen_by": command.actor_id,
            "reason": command.reason,
            "original_slot_index": current_slot
        });

        sqlx::query(
            "INSERT INTO subscription_events (event_id, aggregate_id, event_type, event_data, event_version, occurred_at, actor_id, correlation_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
        )
        .bind(event_id_frozen)
        .bind(sub.id)
        .bind("SubscriptionFrozen")
        .bind(&frozen_event_data)
        .bind(new_version)
        .bind(occurred_at)
        .bind(command.actor_id)
        .bind(command.correlation_id)
        .execute(&mut *tx)
        .await?;
        
        // Insert to Outbox (Payload is the full event structure)
        let full_frozen_event = serde_json::json!({
            "event_id": event_id_frozen,
            "aggregate_id": sub.id,
            "event_type": "SubscriptionFrozen",
            "event_data": frozen_event_data,
            "event_version": new_version,
            "occurred_at": occurred_at,
            "actor_id": command.actor_id,
            "correlation_id": command.correlation_id
        });

        sqlx::query(
            "INSERT INTO outbox (id, event_id, event_type, payload) VALUES ($1, $2, $3, $4)"
        )
        .bind(Uuid::new_v4())
        .bind(event_id_frozen)
        .bind("SubscriptionFrozen")
        .bind(&full_frozen_event)
        .execute(&mut *tx)
        .await?;

        // 7. Create SlotsShifted Event (Queue Aggregate)
        if !affected_rows.is_empty() {
             let event_id_shifted = Uuid::new_v4();
             let affected_list: Vec<_> = affected_rows.iter().map(|s| {
                 serde_json::json!({
                     "subscription_id": s.id,
                     "old_slot": s.slot_index,
                     "new_slot": s.slot_index.unwrap() - 1
                 })
             }).collect();
             
             let shifted_event_data = serde_json::json!({
                 "queue_id": queue_id,
                 "affected_subscriptions": affected_list,
                 "shift_direction": "left",
                 "shift_amount": 1
             });
             
             sqlx::query(
                "INSERT INTO subscription_events (event_id, aggregate_id, aggregate_type, event_type, event_data, event_version, occurred_at, actor_id, correlation_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
             )
             .bind(event_id_shifted)
             .bind(queue_id)
             .bind("Queue")
             .bind("SlotsShifted")
             .bind(&shifted_event_data)
             .bind(1) // Assuming version 1 for now
             .bind(occurred_at)
             .bind(command.actor_id)
             .bind(command.correlation_id)
             .execute(&mut *tx)
             .await?;
        }

        tx.commit().await?;

        Ok(())
    }
}

pub struct UnfreezeSubscriptionHandler;

impl CommandHandler<UnfreezeSubscription> for UnfreezeSubscriptionHandler {
    type Output = ();

    async fn handle(&self, command: UnfreezeSubscription, pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
        let mut tx = pool.begin().await?;

        // 1. Lock and Get Subscription
        let sub_opt: Option<Subscription> = sqlx::query_as(
            "SELECT * FROM subscriptions WHERE id = $1 FOR UPDATE"
        )
        .bind(command.subscription_id)
        .fetch_optional(&mut *tx)
        .await?;

        let sub = match sub_opt {
            Some(s) => s,
            None => return Err(sqlx::Error::RowNotFound),
        };

        // 2. Validate
        if sub.status != SubscriptionStatus::Frozen {
             return Err(sqlx::Error::Protocol(format!("Subscription {} is not frozen", sub.id).into()));
        }

        if sub.owner_id != command.actor_id {
             return Err(sqlx::Error::Protocol("Permission denied".into()));
        }

        // 3. Calculate Freeze Duration
        let frozen_event_opt: Option<crate::entities::SubscriptionEvent> = sqlx::query_as(
            "SELECT * FROM subscription_events WHERE aggregate_id = $1 AND event_type = 'SubscriptionFrozen' ORDER BY event_version DESC LIMIT 1"
        )
        .bind(sub.id)
        .fetch_optional(&mut *tx)
        .await?;

        let frozen_event = frozen_event_opt.ok_or(sqlx::Error::Protocol("Frozen subscription has no freeze event".into()))?;
        let now = chrono::Utc::now();
        let freeze_duration_chrono = now - frozen_event.occurred_at;
        
        let original_slot = frozen_event.event_data.get("original_slot_index")
            .and_then(|v| v.as_i64())
            .unwrap_or(1) as i32;

        // 4. Shift Slots Right to make room for re-insertion
        sqlx::query(
            "UPDATE subscriptions SET slot_index = slot_index + 1 WHERE queue_id = $1 AND slot_index >= $2"
        )
        .bind(sub.queue_id)
        .bind(original_slot)
        .execute(&mut *tx)
        .await?;

        // 5. Update Subscription
        let new_expiration = sub.adjusted_expiration_date + freeze_duration_chrono;
        let new_version = sub.version + 1;
        
        // Convert to PgInterval for database update
        let duration_ms = freeze_duration_chrono.num_milliseconds();
        let interval = sqlx::postgres::types::PgInterval {
            months: 0,
            days: 0,
            microseconds: duration_ms * 1000,
        };

        sqlx::query(
            "UPDATE subscriptions SET status = 'Active', slot_index = $1, adjusted_expiration_date = $2, total_freeze_duration = total_freeze_duration + $3, version = $4 WHERE id = $5"
        )
        .bind(original_slot)
        .bind(new_expiration)
        .bind(interval)
        .bind(new_version)
        .bind(sub.id)
        .execute(&mut *tx)
        .await?;

        // 6. Create Events
        let event_id_unfrozen = Uuid::new_v4();
        let unfrozen_event_data = serde_json::json!({
            "unfrozen_at": now,
            "frozen_duration": format!("{}ms", duration_ms),
            "reinsert_slot_index": original_slot,
            "expiration_extended_by": format!("{}ms", duration_ms)
        });

        sqlx::query(
            "INSERT INTO subscription_events (event_id, aggregate_id, event_type, event_data, event_version, occurred_at, actor_id, correlation_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
        )
        .bind(event_id_unfrozen)
        .bind(sub.id)
        .bind("SubscriptionUnfrozen")
        .bind(&unfrozen_event_data)
        .bind(new_version)
        .bind(now)
        .bind(command.actor_id)
        .bind(command.correlation_id)
        .execute(&mut *tx)
        .await?;

        // Insert to Outbox
        let full_unfrozen_event = serde_json::json!({
            "event_id": event_id_unfrozen,
            "aggregate_id": sub.id,
            "event_type": "SubscriptionUnfrozen",
            "event_data": unfrozen_event_data,
            "event_version": new_version,
            "occurred_at": now,
            "actor_id": command.actor_id,
            "correlation_id": command.correlation_id
        });

        sqlx::query(
            "INSERT INTO outbox (id, event_id, event_type, payload) VALUES ($1, $2, $3, $4)"
        )
        .bind(Uuid::new_v4())
        .bind(event_id_unfrozen)
        .bind("SubscriptionUnfrozen")
        .bind(&full_unfrozen_event)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{FreezeSubscription, UnfreezeSubscription};

    struct MockHandler;

    impl CommandHandler<FreezeSubscription> for MockHandler {
        type Output = ();
        async fn handle(&self, _command: FreezeSubscription, _pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
            Ok(())
        }
    }

    impl CommandHandler<UnfreezeSubscription> for MockHandler {
        type Output = ();
        async fn handle(&self, _command: UnfreezeSubscription, _pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
            Ok(())
        }
    }

    #[test]
    fn test_handler_trait_compilation() {
        // This test ensures the trait can be implemented as expected.
        let _handler = MockHandler;
    }
}