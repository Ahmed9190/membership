use super::subscription::Subscription;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Queue {
    pub id: Uuid,
    pub max_slot_index: i32,
    pub subscription_count: i32,
    pub last_shift_at: Option<DateTime<Utc>>,
    pub version: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QueueEvent {
    SlotsShifted {
        queue_id: Uuid,
        affected_subscriptions: Vec<SlotChange>,
        shift_direction: String, // "left" | "right"
        shift_amount: i32,
        triggered_by_event: Option<Uuid>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotChange {
    pub subscription_id: Uuid,
    pub old_slot: i32,
    pub new_slot: i32,
}

impl Queue {
    pub fn new(id: Uuid) -> Self {
        Self {
            id,
            max_slot_index: 0,
            subscription_count: 0,
            last_shift_at: None,
            version: 1,
        }
    }

    pub fn calculate_shift_for_freeze(
        &self,
        _frozen_slot: i32,
        subscriptions_after_slot: Vec<&Subscription>,
    ) -> QueueEvent {
        let mut changes = Vec::new();
        for sub in subscriptions_after_slot {
            if let Some(slot) = sub.slot_index {
                changes.push(SlotChange {
                    subscription_id: sub.id,
                    old_slot: slot,
                    new_slot: slot - 1,
                });
            }
        }

        QueueEvent::SlotsShifted {
            queue_id: self.id,
            affected_subscriptions: changes,
            shift_direction: "left".to_string(),
            shift_amount: 1,
            triggered_by_event: None,
        }
    }

    pub fn calculate_shift_for_unfreeze(
        &self,
        reinsert_slot: i32,
        subscriptions_at_or_after: Vec<&Subscription>,
    ) -> QueueEvent {
        let mut changes = Vec::new();
        for sub in subscriptions_at_or_after {
            // Logic: if sub.slot_index >= reinsert_slot, shift right
            if let Some(slot) = sub.slot_index {
                if slot >= reinsert_slot {
                    changes.push(SlotChange {
                        subscription_id: sub.id,
                        old_slot: slot,
                        new_slot: slot + 1,
                    });
                }
            }
        }

        QueueEvent::SlotsShifted {
            queue_id: self.id,
            affected_subscriptions: changes,
            shift_direction: "right".to_string(),
            shift_amount: 1,
            triggered_by_event: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::subscription::{Subscription, SubscriptionStatus};
    use chrono::Duration;

    #[test]
    fn test_calculate_shift_for_freeze() {
        let queue_id = Uuid::new_v4();
        let queue = Queue::new(queue_id);

        let sub1 = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            queue_id,
            Duration::days(30),
            Some(6),
        );
        let sub2 = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            queue_id,
            Duration::days(30),
            Some(7),
        );

        let subs = vec![&sub1, &sub2];
        let event = queue.calculate_shift_for_freeze(5, subs);

        if let QueueEvent::SlotsShifted {
            affected_subscriptions,
            shift_direction,
            ..
        } = event
        {
            assert_eq!(shift_direction, "left");
            assert_eq!(affected_subscriptions.len(), 2);
            assert_eq!(affected_subscriptions[0].old_slot, 6);
            assert_eq!(affected_subscriptions[0].new_slot, 5);
            assert_eq!(affected_subscriptions[1].old_slot, 7);
            assert_eq!(affected_subscriptions[1].new_slot, 6);
        } else {
            panic!("Wrong event type");
        }
    }

    #[test]
    fn test_calculate_shift_for_unfreeze() {
        let queue_id = Uuid::new_v4();
        let queue = Queue::new(queue_id);

        let sub1 = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            queue_id,
            Duration::days(30),
            Some(5),
        );
        let sub2 = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            queue_id,
            Duration::days(30),
            Some(6),
        );

        let subs = vec![&sub1, &sub2];
        // We are unfreezing something into slot 5, so existing 5 and 6 must move to 6 and 7.
        let event = queue.calculate_shift_for_unfreeze(5, subs);

        if let QueueEvent::SlotsShifted {
            affected_subscriptions,
            shift_direction,
            ..
        } = event
        {
            assert_eq!(shift_direction, "right");
            assert_eq!(affected_subscriptions.len(), 2);
            // sub1: 5 -> 6
            assert_eq!(affected_subscriptions[0].old_slot, 5);
            assert_eq!(affected_subscriptions[0].new_slot, 6);
            // sub2: 6 -> 7
            assert_eq!(affected_subscriptions[1].old_slot, 6);
            assert_eq!(affected_subscriptions[1].new_slot, 7);
        } else {
            panic!("Wrong event type");
        }
    }
}
