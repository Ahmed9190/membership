use crate::domain::subscription::{Subscription, SubscriptionEvent};
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait SubscriptionRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subscription>, anyhow::Error>;
    async fn save(
        &self,
        subscription: &Subscription,
        events: &[SubscriptionEvent],
    ) -> Result<(), anyhow::Error>;
    async fn find_by_queue_and_slot_gt(
        &self,
        queue_id: Uuid,
        slot: i32,
    ) -> Result<Vec<Subscription>, anyhow::Error>;
    async fn update_batch(&self, subscriptions: &[Subscription]) -> Result<(), anyhow::Error>;
}
