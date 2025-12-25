use uuid::Uuid;
use chrono::{DateTime, Utc};
use serde::{Serialize, Deserialize};

/// Event emitted when a subscription is frozen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionFrozen {
    pub subscription_id: Uuid,
    pub frozen_at: DateTime<Utc>,
    pub frozen_by: Uuid,
    pub reason: String,
    pub original_slot_index: Option<i32>,
}

/// Details of a slot shift for a single subscription.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotShift {
    pub subscription_id: Uuid,
    pub old_slot: Option<i32>,
    pub new_slot: Option<i32>,
}

/// Event emitted when slots are shifted within a queue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotsShifted {
    pub queue_id: Uuid,
    pub affected_subscriptions: Vec<SlotShift>,
    pub shift_direction: String, // "left" or "right"
}

/// Event emitted when a subscription is unfrozen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionUnfrozen {
    pub subscription_id: Uuid,
    pub unfrozen_at: DateTime<Utc>,
    pub frozen_duration: String, // interval string
    pub reinsert_slot_index: Option<i32>,
    pub expiration_extended_by: String, // interval string
}

/// Event emitted when an expiration date is recalculated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpirationDateRecalculated {
    pub subscription_id: Uuid,
    pub old_expiration: DateTime<Utc>,
    pub new_expiration: DateTime<Utc>,
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_subscription_frozen() {
        let event = SubscriptionFrozen {
            subscription_id: Uuid::new_v4(),
            frozen_at: Utc::now(),
            frozen_by: Uuid::new_v4(),
            reason: "Vacation".to_string(),
            original_slot_index: Some(5),
        };

        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["reason"], "Vacation");
        assert_eq!(json["original_slot_index"], 5);
    }

    #[test]
    fn test_serialize_slots_shifted() {
        let event = SlotsShifted {
            queue_id: Uuid::new_v4(),
            affected_subscriptions: vec![
                SlotShift {
                    subscription_id: Uuid::new_v4(),
                    old_slot: Some(5),
                    new_slot: Some(4),
                }
            ],
            shift_direction: "left".to_string(),
        };

        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["shift_direction"], "left");
        assert_eq!(json["affected_subscriptions"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_serialize_subscription_unfrozen() {
        let event = SubscriptionUnfrozen {
            subscription_id: Uuid::new_v4(),
            unfrozen_at: Utc::now(),
            frozen_duration: "1 month".to_string(), // Simplified for test
            reinsert_slot_index: Some(5),
            expiration_extended_by: "1 month".to_string(),
        };

        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["reinsert_slot_index"], 5);
    }

    #[test]
    fn test_serialize_expiration_date_recalculated() {
        let event = ExpirationDateRecalculated {
            subscription_id: Uuid::new_v4(),
            old_expiration: Utc::now(),
            new_expiration: Utc::now() + chrono::Duration::days(30),
            reason: "unfreeze".to_string(),
        };

        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["reason"], "unfreeze");
    }
}
