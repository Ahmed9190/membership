use crate::domain::repository::SubscriptionRepository;
use crate::domain::subscription::{
    BillingInfo, Subscription, SubscriptionEvent, SubscriptionStatus,
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use std::convert::TryFrom;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct SubscriptionRow {
    id: Uuid,
    owner_id: Uuid,
    plan_id: Uuid,
    status: String,
    slot_index: Option<i32>,
    queue_id: Uuid,
    created_at: DateTime<Utc>,
    term_length: sqlx::postgres::types::PgInterval,
    original_expiration_date: DateTime<Utc>,
    adjusted_expiration_date: DateTime<Utc>,
    total_freeze_duration: sqlx::postgres::types::PgInterval,
    version: i32,
    last_modified_at: DateTime<Utc>,
    last_modified_by: Option<Uuid>,
}

pub struct PostgresSubscriptionRepository {
    pool: PgPool,
}

impl PostgresSubscriptionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn interval_to_duration(interval: &sqlx::postgres::types::PgInterval) -> Duration {
    let days_ms = interval.days as i64 * 24 * 60 * 60 * 1000;
    let micros = interval.microseconds;
    Duration::milliseconds(days_ms) + Duration::microseconds(micros)
}

fn duration_to_interval(duration: Duration) -> sqlx::postgres::types::PgInterval {
    sqlx::postgres::types::PgInterval {
        months: 0,
        days: 0,
        microseconds: duration.num_microseconds().unwrap_or(0),
    }
}

impl TryFrom<SubscriptionRow> for Subscription {
    type Error = anyhow::Error;

    fn try_from(row: SubscriptionRow) -> Result<Self, Self::Error> {
        let status = match row.status.as_str() {
            "Active" => SubscriptionStatus::Active,
            "Frozen" => SubscriptionStatus::Frozen,
            "PendingFreeze" => SubscriptionStatus::PendingFreeze,
            "Unfreezing" => SubscriptionStatus::Unfreezing,
            "PendingTransfer" => SubscriptionStatus::PendingTransfer,
            "Transferring" => SubscriptionStatus::Transferring,
            "PendingOwnershipTransfer" => SubscriptionStatus::PendingOwnershipTransfer,
            "OwnershipTransferring" => SubscriptionStatus::OwnershipTransferring,
            "OwnershipTransferred" => SubscriptionStatus::OwnershipTransferred,
            "Cancelled" => SubscriptionStatus::Cancelled,
            "Suspended" => SubscriptionStatus::Suspended,
            "PendingSuspension" => SubscriptionStatus::PendingSuspension,
            "Reactivating" => SubscriptionStatus::Reactivating,
            "PendingCancellation" => SubscriptionStatus::PendingCancellation,
            "Paused" => SubscriptionStatus::Paused,
            "Expired" => SubscriptionStatus::Expired,
            "Migrated" => SubscriptionStatus::Migrated,
            "Archived" => SubscriptionStatus::Archived,
            "PendingDeletion" => SubscriptionStatus::PendingDeletion,
            "Disputed" => SubscriptionStatus::Disputed,
            "OnHold" => SubscriptionStatus::OnHold,
            "Trial" => SubscriptionStatus::Trial,
            "LegalHold" => SubscriptionStatus::LegalHold,
            _ => return Err(anyhow::anyhow!("Unknown status string: {}", row.status)),
        };

        Ok(Subscription {
            id: row.id,
            owner_id: row.owner_id,
            plan_id: row.plan_id,
            status,
            slot_index: row.slot_index,
            queue_id: row.queue_id,
            created_at: row.created_at,
            term_length: interval_to_duration(&row.term_length),
            original_expiration_date: row.original_expiration_date,
            adjusted_expiration_date: row.adjusted_expiration_date,
            total_freeze_duration: interval_to_duration(&row.total_freeze_duration),
            version: row.version,
            last_modified_at: row.last_modified_at,
            last_modified_by: row.last_modified_by,
            billing: BillingInfo::default(),
            trial_info: None,
            parent_subscription_id: None,
            is_addon: false,
            tenant_id: None,
            freeze_scheduled_at: None,
            transfer_scheduled_at: None,
            cancelled_at: None,
            suspended_at: None,
            original_slot_before_freeze: None,
            metadata: std::collections::HashMap::new(),
        })
    }
}

#[async_trait]
impl SubscriptionRepository for PostgresSubscriptionRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subscription>, anyhow::Error> {
        let row: Option<SubscriptionRow> = sqlx::query_as(
            r#"
            SELECT 
                id, owner_id, plan_id, status, slot_index, queue_id, 
                created_at, term_length, original_expiration_date, 
                adjusted_expiration_date, total_freeze_duration, 
                version, last_modified_at, last_modified_by
            FROM subscriptions
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(r) = row {
            let sub = Subscription::try_from(r)?;
            return Ok(Some(sub));
        }

        Ok(None)
    }

    async fn save(
        &self,
        subscription: &Subscription,
        events: &[SubscriptionEvent],
    ) -> Result<(), anyhow::Error> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                id, owner_id, plan_id, status, slot_index, queue_id, 
                created_at, term_length, original_expiration_date, 
                adjusted_expiration_date, total_freeze_duration, 
                version, last_modified_at, last_modified_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            ON CONFLICT (id) DO UPDATE SET
                status = EXCLUDED.status,
                slot_index = EXCLUDED.slot_index,
                queue_id = EXCLUDED.queue_id,
                adjusted_expiration_date = EXCLUDED.adjusted_expiration_date,
                total_freeze_duration = EXCLUDED.total_freeze_duration,
                version = EXCLUDED.version,
                last_modified_at = EXCLUDED.last_modified_at,
                last_modified_by = EXCLUDED.last_modified_by
            "#,
        )
        .bind(subscription.id)
        .bind(subscription.owner_id)
        .bind(subscription.plan_id)
        .bind(format!("{:?}", subscription.status))
        .bind(subscription.slot_index)
        .bind(subscription.queue_id)
        .bind(subscription.created_at)
        .bind(duration_to_interval(subscription.term_length))
        .bind(subscription.original_expiration_date)
        .bind(subscription.adjusted_expiration_date)
        .bind(duration_to_interval(subscription.total_freeze_duration))
        .bind(subscription.version)
        .bind(subscription.last_modified_at)
        .bind(subscription.last_modified_by)
        .execute(&mut *tx)
        .await?;

        for event in events {
            let event_id = Uuid::new_v4();
            let payload = serde_json::to_value(event)?;
            let event_type = payload
                .as_object()
                .and_then(|o| o.keys().next())
                .unwrap_or(&"Unknown".to_string())
                .to_string();

            sqlx::query(
                r#"
                INSERT INTO subscription_events (
                    event_id, aggregate_id, event_type, event_data, event_version, occurred_at
                )
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(event_id)
            .bind(subscription.id)
            .bind(&event_type)
            .bind(&payload)
            .bind(subscription.version)
            .bind(Utc::now())
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO outbox (id, event_id, event_type, payload)
                VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(event_id)
            .bind(&event_type)
            .bind(&payload)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    async fn find_by_queue_and_slot_gt(
        &self,
        queue_id: Uuid,
        slot: i32,
    ) -> Result<Vec<Subscription>, anyhow::Error> {
        let rows: Vec<SubscriptionRow> = sqlx::query_as(
            r#"
            SELECT 
                id, owner_id, plan_id, status, slot_index, queue_id, 
                created_at, term_length, original_expiration_date, 
                adjusted_expiration_date, total_freeze_duration, 
                version, last_modified_at, last_modified_by
            FROM subscriptions
            WHERE queue_id = $1 AND slot_index > $2
            ORDER BY slot_index ASC
            "#,
        )
        .bind(queue_id)
        .bind(slot)
        .fetch_all(&self.pool)
        .await?;

        let mut subs = Vec::new();
        for r in rows {
            subs.push(Subscription::try_from(r)?);
        }
        Ok(subs)
    }

    async fn update_batch(&self, subscriptions: &[Subscription]) -> Result<(), anyhow::Error> {
        let mut tx = self.pool.begin().await?;

        for sub in subscriptions {
            sqlx::query(
                r#"
                UPDATE subscriptions SET
                    slot_index = $1,
                    version = $2,
                    last_modified_at = $3
                WHERE id = $4
                "#,
            )
            .bind(sub.slot_index)
            .bind(sub.version)
            .bind(Utc::now())
            .bind(sub.id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }
}
