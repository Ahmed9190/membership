use uuid::Uuid;
use chrono::{DateTime, Utc, Duration};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum SubscriptionStatus {
    Active,
    Frozen,
    PendingFreeze,
    Unfreezing,
    PendingTransfer,
    Transferring,
    Cancelled,
    Suspended,
    Expired,
}

#[derive(Debug, Clone)]
pub struct Subscription {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub status: SubscriptionStatus,
    pub slot_index: Option<i32>,
    pub queue_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub original_expiration_date: DateTime<Utc>,
    pub adjusted_expiration_date: DateTime<Utc>,
    pub total_freeze_duration: Duration,
    pub version: i32,
}

impl Subscription {
    pub fn new(owner_id: Uuid, queue_id: Uuid, expiration_date: DateTime<Utc>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            owner_id,
            status: SubscriptionStatus::Active,
            slot_index: None,
            queue_id,
            created_at: now,
            original_expiration_date: expiration_date,
            adjusted_expiration_date: expiration_date,
            total_freeze_duration: Duration::zero(),
            version: 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use chrono::Utc;

    #[test]
    fn test_create_subscription() {
        let owner_id = Uuid::new_v4();
        let queue_id = Uuid::new_v4();
        let now = Utc::now();
        let expiration = now + Duration::days(30);

        let sub = Subscription::new(owner_id, queue_id, expiration);

        assert_eq!(sub.owner_id, owner_id);
        assert_eq!(sub.queue_id, queue_id);
        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.version, 1);
        assert_eq!(sub.total_freeze_duration, Duration::zero());
    }
}