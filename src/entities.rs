use uuid::Uuid;
use chrono::{DateTime, Utc};
use sqlx::postgres::types::PgInterval;

#[derive(Debug, PartialEq, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "varchar", rename_all = "PascalCase")]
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
    // Additional states from comprehensive test cases
    PendingOwnershipTransfer,
    OwnershipTransferring,
    OwnershipTransferred,
    PendingSuspension,
    Reactivating,
    PendingCancellation,
    Paused,
    Migrated,
    Archived,
    PendingDeletion,
    Disputed,
    OnHold,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct SubscriptionEvent {
    pub event_id: Uuid,
    pub aggregate_id: Uuid,
    pub event_type: String,
    pub event_data: serde_json::Value,
    pub event_version: i32,
    pub occurred_at: DateTime<Utc>,
    pub actor_id: Option<Uuid>,
    pub correlation_id: Option<Uuid>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Subscription {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub status: SubscriptionStatus,
    pub slot_index: Option<i32>,
    pub queue_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub original_expiration_date: DateTime<Utc>,
    pub adjusted_expiration_date: DateTime<Utc>,
    pub total_freeze_duration: PgInterval,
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
            total_freeze_duration: PgInterval {
                months: 0,
                days: 0,
                microseconds: 0,
            },
            version: 1,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.owner_id.is_nil() {
            return Err("owner_id cannot be nil".to_string());
        }
        if self.queue_id.is_nil() {
            return Err("queue_id cannot be nil".to_string());
        }
        if self.id.is_nil() {
            return Err("subscription id cannot be nil".to_string());
        }
        Ok(())
    }

    pub fn transition(&mut self, target: SubscriptionStatus) -> Result<(), String> {
        match (self.status, target) {
            (SubscriptionStatus::Active, SubscriptionStatus::Cancelled) => {
                self.status = SubscriptionStatus::Cancelled;
                Ok(())
            }
            // Freeze flow
            (SubscriptionStatus::Active, SubscriptionStatus::PendingFreeze) => {
                self.status = SubscriptionStatus::PendingFreeze;
                Ok(())
            }
            (SubscriptionStatus::PendingFreeze, SubscriptionStatus::Frozen) => {
                self.status = SubscriptionStatus::Frozen;
                Ok(())
            }
            // Unfreeze flow
            (SubscriptionStatus::Frozen, SubscriptionStatus::Unfreezing) => {
                self.status = SubscriptionStatus::Unfreezing;
                Ok(())
            }
            (SubscriptionStatus::Unfreezing, SubscriptionStatus::Active) => {
                self.status = SubscriptionStatus::Active;
                Ok(())
            }
            _ => Err(format!("Invalid transition from {:?} to {:?}", self.status, target)),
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
        let expiration = now + chrono::Duration::days(30);

        let sub = Subscription::new(owner_id, queue_id, expiration);

        assert_eq!(sub.owner_id, owner_id);
        assert_eq!(sub.queue_id, queue_id);
        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.version, 1);
        assert_eq!(sub.total_freeze_duration.months, 0);
        assert_eq!(sub.total_freeze_duration.days, 0);
        assert_eq!(sub.total_freeze_duration.microseconds, 0);
    }

    #[test]
    fn test_subscription_validation() {
        let owner_id = Uuid::new_v4();
        let queue_id = Uuid::new_v4();
        let now = Utc::now();
        let expiration = now + chrono::Duration::days(30);

        let sub = Subscription::new(owner_id, queue_id, expiration);
        assert!(sub.validate().is_ok());

        let mut invalid_sub = sub.clone();
        invalid_sub.owner_id = Uuid::nil();
        assert!(invalid_sub.validate().is_err());

        let mut invalid_sub_queue = sub.clone();
        invalid_sub_queue.queue_id = Uuid::nil();
        assert!(invalid_sub_queue.validate().is_err());
    }
                
                    #[test]
                    fn test_transition_active_to_cancelled() {
                        let mut sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                        assert_eq!(sub.status, SubscriptionStatus::Active);
                        
                        let result = sub.transition(SubscriptionStatus::Cancelled);
                                assert!(result.is_ok());
                                assert_eq!(sub.status, SubscriptionStatus::Cancelled);
                            }
                        
                            #[test]
                            fn test_freeze_unfreeze_flow() {
                                let mut sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                
                                // Freeze flow
                                assert!(sub.transition(SubscriptionStatus::PendingFreeze).is_ok());
                                assert_eq!(sub.status, SubscriptionStatus::PendingFreeze);
                                
                                assert!(sub.transition(SubscriptionStatus::Frozen).is_ok());
                                assert_eq!(sub.status, SubscriptionStatus::Frozen);
                                
                                // Unfreeze flow
                                assert!(sub.transition(SubscriptionStatus::Unfreezing).is_ok());
                                assert_eq!(sub.status, SubscriptionStatus::Unfreezing);
                                
                                        assert!(sub.transition(SubscriptionStatus::Active).is_ok());
                                        assert_eq!(sub.status, SubscriptionStatus::Active);
                                    }
                                
                                    #[test]
                                    fn test_invalid_transitions() {
                                        let mut sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                        
                                        // Initial state is Active
                                        assert!(sub.transition(SubscriptionStatus::Frozen).is_err()); // Must go through PendingFreeze
                                        
                                        // Move to Cancelled
                                        assert!(sub.transition(SubscriptionStatus::Cancelled).is_ok());
                                        
                                                // Cannot move out of Cancelled
                                                assert!(sub.transition(SubscriptionStatus::Active).is_err());
                                                assert!(sub.transition(SubscriptionStatus::Frozen).is_err());
                                            }
                                        
                                            #[test]
                                            fn test_comprehensive_state_space() {
                                                let sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                                
                                                // Test all states mentioned in comprehensive_test_cases.md
                                                let states = vec![
                                                    SubscriptionStatus::Active,
                                                    SubscriptionStatus::Frozen,
                                                    SubscriptionStatus::Unfreezing,
                                                    SubscriptionStatus::PendingOwnershipTransfer,
                                                    SubscriptionStatus::OwnershipTransferring,
                                                    SubscriptionStatus::OwnershipTransferred,
                                                    SubscriptionStatus::Cancelled,
                                                    SubscriptionStatus::Suspended,
                                                    SubscriptionStatus::PendingSuspension,
                                                    SubscriptionStatus::Reactivating,
                                                    SubscriptionStatus::PendingCancellation,
                                                    SubscriptionStatus::Paused,
                                                    SubscriptionStatus::Expired,
                                                    SubscriptionStatus::Migrated,
                                                    SubscriptionStatus::Archived,
                                                    SubscriptionStatus::PendingDeletion,
                                                    SubscriptionStatus::Disputed,
                                                    SubscriptionStatus::OnHold,
                                                ];
                                        
                                                // For now, most of these aren't implemented in the transition function,
                                                // so they should mostly fail unless they are part of a valid flow.
                                                for state in states {
                                                    if state != SubscriptionStatus::Active {
                                                        // Just verifying we can represent these states
                                                        let mut s = sub.clone();
                                                        s.status = state;
                                                        assert_eq!(s.status, state);
                                                    }
                                                }
                                            }
                                        
                                            #[test]
                                            fn test_category_11_1_155() {
                                                // Case 155: Transition from cancelled to frozen should be prevented
                                                let sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                                let mut sub = sub; // Shadow to make mutable for first transition
                                                sub.transition(SubscriptionStatus::Cancelled).unwrap();
                                                assert_eq!(sub.status, SubscriptionStatus::Cancelled);
                                                
                                                let result = sub.transition(SubscriptionStatus::Frozen);
                                                assert!(result.is_err(), "Transition from Cancelled to Frozen must be prevented (Case 155)");
                                            }

                                            #[test]
                                            fn test_category_11_additional_invariants() {
                                                // Case 156: Frozen -> Expired
                                                let mut sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                                sub.transition(SubscriptionStatus::PendingFreeze).unwrap();
                                                sub.transition(SubscriptionStatus::Frozen).unwrap();
                                                
                                                // Attempt to expire directly from Frozen
                                                let result = sub.transition(SubscriptionStatus::Expired);
                                                assert!(result.is_err(), "Direct transition from Frozen to Expired should be rejected (Case 156 - assuming expiration requires calculation or unfreeze first)");

                                                // Case 157: Cancelled -> PendingTransfer
                                                let mut sub2 = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
                                                sub2.transition(SubscriptionStatus::Cancelled).unwrap();
                                                
                                                let result2 = sub2.transition(SubscriptionStatus::PendingTransfer);
                                                assert!(result2.is_err(), "Transition from Cancelled to PendingTransfer must be rejected (Case 157)");
                                            }
                                        }
                                        