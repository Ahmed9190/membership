use crate::entities::{Subscription, SubscriptionEvent};
use uuid::Uuid;
use sqlx::PgPool;

pub trait SubscriptionRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subscription>, sqlx::Error>;
    async fn save(&self, subscription: &Subscription) -> Result<(), sqlx::Error>;
    async fn append_event(&self, event: &SubscriptionEvent) -> Result<(), sqlx::Error>;
}

pub struct PostgresSubscriptionRepository {
    pool: PgPool,
}

impl PostgresSubscriptionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl SubscriptionRepository for PostgresSubscriptionRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subscription>, sqlx::Error> {
        sqlx::query_as::<_, Subscription>(
            "SELECT id, owner_id, status, slot_index, queue_id, created_at, \
             original_expiration_date, adjusted_expiration_date, total_freeze_duration, version \
             FROM subscriptions WHERE id = $1"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
    }

    async fn save(&self, subscription: &Subscription) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO subscriptions (id, owner_id, status, slot_index, queue_id, created_at, \
             original_expiration_date, adjusted_expiration_date, total_freeze_duration, version) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \
             owner_id = EXCLUDED.owner_id, \
             status = EXCLUDED.status, \
             slot_index = EXCLUDED.slot_index, \
             queue_id = EXCLUDED.queue_id, \
             original_expiration_date = EXCLUDED.original_expiration_date, \
             adjusted_expiration_date = EXCLUDED.adjusted_expiration_date, \
             total_freeze_duration = EXCLUDED.total_freeze_duration, \
             version = EXCLUDED.version \
             WHERE subscriptions.version < EXCLUDED.version"
        )
        .bind(subscription.id)
        .bind(subscription.owner_id)
        .bind(subscription.status)
        .bind(subscription.slot_index)
        .bind(subscription.queue_id)
        .bind(subscription.created_at)
        .bind(subscription.original_expiration_date)
        .bind(subscription.adjusted_expiration_date)
        .bind(subscription.total_freeze_duration)
        .bind(subscription.version)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn append_event(&self, event: &SubscriptionEvent) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO subscription_events (event_id, aggregate_id, event_type, event_data, \
             event_version, occurred_at, actor_id, correlation_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
        )
        .bind(event.event_id)
        .bind(event.aggregate_id)
        .bind(event.event_type.as_str())
        .bind(&event.event_data)
        .bind(event.event_version)
        .bind(event.occurred_at)
        .bind(event.actor_id)
        .bind(event.correlation_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
