use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionStatus {
    Active,
    Frozen,
    PendingFreeze,
    Unfreezing,
    PendingTransfer,
    Transferring,
    PendingOwnershipTransfer,
    OwnershipTransferring,
    OwnershipTransferred,
    Cancelled,
    Suspended,
    PendingSuspension,
    Reactivating,
    PendingCancellation,
    Paused,
    Expired,
    Migrated,
    Archived,
    PendingDeletion,
    Disputed,
    OnHold,
    Trial,
    LegalHold,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillingCyclePhase {
    Start,
    Middle,
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingInfo {
    pub cycle_start: DateTime<Utc>,
    pub cycle_end: DateTime<Utc>,
    pub amount_cents: i64,
    pub currency: String,
    pub pending_renewal: bool,
    pub last_payment_failed: bool,
    pub credits_cents: i64,
    pub prepaid_until: Option<DateTime<Utc>>,
    pub promo_code: Option<String>,
    pub promo_transferable: bool,
}

impl Default for BillingInfo {
    fn default() -> Self {
        let now = Utc::now();
        Self {
            cycle_start: now,
            cycle_end: now + Duration::days(30),
            amount_cents: 999,
            currency: "USD".to_string(),
            pending_renewal: false,
            last_payment_failed: false,
            credits_cents: 0,
            prepaid_until: None,
            promo_code: None,
            promo_transferable: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialInfo {
    pub trial_start: DateTime<Utc>,
    pub trial_end: DateTime<Utc>,
    pub trial_paused: bool,
    pub trial_pause_start: Option<DateTime<Utc>>,
    pub converted_to_paid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub plan_id: Uuid,
    pub status: SubscriptionStatus,
    pub slot_index: Option<i32>,
    pub queue_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub term_length: Duration,
    pub original_expiration_date: DateTime<Utc>,
    pub adjusted_expiration_date: DateTime<Utc>,
    pub total_freeze_duration: Duration,
    pub version: i32,
    pub last_modified_at: DateTime<Utc>,
    pub last_modified_by: Option<Uuid>,
    // Extended fields for full feature support
    pub billing: BillingInfo,
    pub trial_info: Option<TrialInfo>,
    pub parent_subscription_id: Option<Uuid>,
    pub is_addon: bool,
    pub tenant_id: Option<Uuid>,
    pub freeze_scheduled_at: Option<DateTime<Utc>>,
    pub transfer_scheduled_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub suspended_at: Option<DateTime<Utc>>,
    pub original_slot_before_freeze: Option<i32>,
    pub metadata: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SubscriptionEvent {
    SubscriptionFrozen {
        subscription_id: Uuid,
        frozen_at: DateTime<Utc>,
        frozen_by: Uuid,
        reason: String,
        original_slot_index: Option<i32>,
    },
    SubscriptionUnfrozen {
        subscription_id: Uuid,
        unfrozen_at: DateTime<Utc>,
        frozen_duration: Duration,
        reinsert_slot_index: i32,
        expiration_extended_by: Duration,
    },
    ExpirationDateRecalculated {
        subscription_id: Uuid,
        old_expiration: DateTime<Utc>,
        new_expiration: DateTime<Utc>,
        reason: String,
        freeze_duration_added: Duration,
    },
    OwnershipTransferInitiated {
        subscription_id: Uuid,
        from_owner: Uuid,
        to_owner: Uuid,
        initiated_at: DateTime<Utc>,
        requires_acceptance: bool,
    },
    OwnershipTransferred {
        subscription_id: Uuid,
        from_owner: Uuid,
        to_owner: Uuid,
        completed_at: DateTime<Utc>,
        old_queue_id: Uuid,
        new_queue_id: Uuid,
        slot_reallocation: SlotReallocation,
    },
    SubscriptionCancelled {
        subscription_id: Uuid,
        cancelled_at: DateTime<Utc>,
        cancelled_by: Uuid,
        reason: String,
        immediate: bool,
    },
    SubscriptionSuspended {
        subscription_id: Uuid,
        suspended_at: DateTime<Utc>,
        reason: String,
    },
    SubscriptionReactivated {
        subscription_id: Uuid,
        reactivated_at: DateTime<Utc>,
        reactivated_by: Uuid,
    },
    BillingCycleProcessed {
        subscription_id: Uuid,
        cycle_start: DateTime<Utc>,
        cycle_end: DateTime<Utc>,
        amount_cents: i64,
        success: bool,
    },
    TrialStarted {
        subscription_id: Uuid,
        trial_end: DateTime<Utc>,
    },
    TrialConverted {
        subscription_id: Uuid,
        converted_at: DateTime<Utc>,
    },
    CreditApplied {
        subscription_id: Uuid,
        amount_cents: i64,
        reason: String,
    },
    RefundIssued {
        subscription_id: Uuid,
        amount_cents: i64,
        reason: String,
    },
    PlanChanged {
        subscription_id: Uuid,
        old_plan_id: Uuid,
        new_plan_id: Uuid,
        effective_at: DateTime<Utc>,
    },
    SlotShifted {
        subscription_id: Uuid,
        old_slot: i32,
        new_slot: i32,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotReallocation {
    pub removed_from_slot: Option<i32>,
    pub inserted_at_slot: i32,
}

impl Subscription {
    pub fn new(
        id: Uuid,
        owner_id: Uuid,
        plan_id: Uuid,
        queue_id: Uuid,
        term_length: Duration,
        slot_index: Option<i32>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id,
            owner_id,
            plan_id,
            status: SubscriptionStatus::Active,
            slot_index,
            queue_id,
            created_at: now,
            term_length,
            original_expiration_date: now + term_length,
            adjusted_expiration_date: now + term_length,
            total_freeze_duration: Duration::zero(),
            version: 1,
            last_modified_at: now,
            last_modified_by: None,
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
        }
    }

    pub fn new_trial(
        id: Uuid,
        owner_id: Uuid,
        plan_id: Uuid,
        queue_id: Uuid,
        trial_days: i64,
        slot_index: Option<i32>,
    ) -> Self {
        let now = Utc::now();
        let mut sub = Self::new(
            id,
            owner_id,
            plan_id,
            queue_id,
            Duration::days(trial_days),
            slot_index,
        );
        sub.status = SubscriptionStatus::Trial;
        sub.trial_info = Some(TrialInfo {
            trial_start: now,
            trial_end: now + Duration::days(trial_days),
            trial_paused: false,
            trial_pause_start: None,
            converted_to_paid: false,
        });
        sub
    }

    pub fn new_addon(
        id: Uuid,
        owner_id: Uuid,
        plan_id: Uuid,
        queue_id: Uuid,
        parent_id: Uuid,
        term_length: Duration,
        slot_index: Option<i32>,
    ) -> Self {
        let mut sub = Self::new(id, owner_id, plan_id, queue_id, term_length, slot_index);
        sub.parent_subscription_id = Some(parent_id);
        sub.is_addon = true;
        sub
    }

    pub fn get_billing_phase(&self) -> BillingCyclePhase {
        let now = Utc::now();
        let cycle_duration = self.billing.cycle_end - self.billing.cycle_start;
        let elapsed = now - self.billing.cycle_start;

        if elapsed < Duration::hours(24) {
            BillingCyclePhase::Start
        } else if self.billing.cycle_end - now < Duration::hours(24) {
            BillingCyclePhase::End
        } else {
            BillingCyclePhase::Middle
        }
    }

    pub fn freeze(&self, actor_id: Uuid, reason: String) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status != SubscriptionStatus::Active && self.status != SubscriptionStatus::Trial {
            return Err("Subscription is not Active".to_string());
        }

        Ok(vec![SubscriptionEvent::SubscriptionFrozen {
            subscription_id: self.id,
            frozen_at: Utc::now(),
            frozen_by: actor_id,
            reason,
            original_slot_index: self.slot_index,
        }])
    }

    pub fn unfreeze(
        &self,
        _actor_id: Uuid,
        reinsert_slot: i32,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status != SubscriptionStatus::Frozen {
            return Err("Subscription is not Frozen".to_string());
        }

        let now = Utc::now();
        let frozen_duration = now - self.last_modified_at;
        let frozen_duration = if frozen_duration < Duration::zero() {
            Duration::zero()
        } else {
            frozen_duration
        };

        let new_expiration = self.adjusted_expiration_date + frozen_duration;

        let unfreeze_event = SubscriptionEvent::SubscriptionUnfrozen {
            subscription_id: self.id,
            unfrozen_at: now,
            frozen_duration,
            reinsert_slot_index: reinsert_slot,
            expiration_extended_by: frozen_duration,
        };

        let expiration_event = SubscriptionEvent::ExpirationDateRecalculated {
            subscription_id: self.id,
            old_expiration: self.adjusted_expiration_date,
            new_expiration,
            reason: "unfreeze".to_string(),
            freeze_duration_added: frozen_duration,
        };

        Ok(vec![unfreeze_event, expiration_event])
    }

    pub fn cancel(
        &self,
        actor_id: Uuid,
        reason: String,
        immediate: bool,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status == SubscriptionStatus::Cancelled {
            return Err("Subscription is already cancelled".to_string());
        }

        Ok(vec![SubscriptionEvent::SubscriptionCancelled {
            subscription_id: self.id,
            cancelled_at: Utc::now(),
            cancelled_by: actor_id,
            reason,
            immediate,
        }])
    }

    pub fn suspend(&self, reason: String) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status == SubscriptionStatus::Suspended {
            return Err("Subscription is already suspended".to_string());
        }
        if self.status == SubscriptionStatus::Cancelled {
            return Err("Cannot suspend cancelled subscription".to_string());
        }

        Ok(vec![SubscriptionEvent::SubscriptionSuspended {
            subscription_id: self.id,
            suspended_at: Utc::now(),
            reason,
        }])
    }

    pub fn reactivate(&self, actor_id: Uuid) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status != SubscriptionStatus::Suspended
            && self.status != SubscriptionStatus::Cancelled
        {
            return Err("Subscription is not suspended or cancelled".to_string());
        }

        Ok(vec![SubscriptionEvent::SubscriptionReactivated {
            subscription_id: self.id,
            reactivated_at: Utc::now(),
            reactivated_by: actor_id,
        }])
    }

    pub fn initiate_transfer(
        &self,
        to_owner: Uuid,
        requires_acceptance: bool,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status != SubscriptionStatus::Active && self.status != SubscriptionStatus::Frozen {
            return Err("Subscription must be Active or Frozen to transfer".to_string());
        }

        Ok(vec![SubscriptionEvent::OwnershipTransferInitiated {
            subscription_id: self.id,
            from_owner: self.owner_id,
            to_owner,
            initiated_at: Utc::now(),
            requires_acceptance,
        }])
    }

    pub fn complete_transfer(
        &self,
        to_owner: Uuid,
        new_queue_id: Uuid,
        new_slot: i32,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        Ok(vec![SubscriptionEvent::OwnershipTransferred {
            subscription_id: self.id,
            from_owner: self.owner_id,
            to_owner,
            completed_at: Utc::now(),
            old_queue_id: self.queue_id,
            new_queue_id,
            slot_reallocation: SlotReallocation {
                removed_from_slot: self.slot_index,
                inserted_at_slot: new_slot,
            },
        }])
    }

    pub fn apply_credit(
        &self,
        amount_cents: i64,
        reason: String,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        Ok(vec![SubscriptionEvent::CreditApplied {
            subscription_id: self.id,
            amount_cents,
            reason,
        }])
    }

    pub fn issue_refund(
        &self,
        amount_cents: i64,
        reason: String,
    ) -> Result<Vec<SubscriptionEvent>, String> {
        Ok(vec![SubscriptionEvent::RefundIssued {
            subscription_id: self.id,
            amount_cents,
            reason,
        }])
    }

    pub fn change_plan(&self, new_plan_id: Uuid) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status == SubscriptionStatus::Cancelled {
            return Err("Cannot change plan on cancelled subscription".to_string());
        }

        Ok(vec![SubscriptionEvent::PlanChanged {
            subscription_id: self.id,
            old_plan_id: self.plan_id,
            new_plan_id,
            effective_at: Utc::now(),
        }])
    }

    pub fn convert_trial(&self) -> Result<Vec<SubscriptionEvent>, String> {
        if self.status != SubscriptionStatus::Trial {
            return Err("Subscription is not in trial".to_string());
        }

        Ok(vec![SubscriptionEvent::TrialConverted {
            subscription_id: self.id,
            converted_at: Utc::now(),
        }])
    }

    pub fn apply(&mut self, event: &SubscriptionEvent) {
        match event {
            SubscriptionEvent::SubscriptionFrozen {
                frozen_at,
                frozen_by,
                original_slot_index,
                ..
            } => {
                self.original_slot_before_freeze = *original_slot_index;
                self.status = SubscriptionStatus::Frozen;
                self.slot_index = None;
                self.last_modified_at = *frozen_at;
                self.last_modified_by = Some(*frozen_by);
                self.version += 1;
            }
            SubscriptionEvent::SubscriptionUnfrozen {
                unfrozen_at,
                frozen_duration,
                reinsert_slot_index,
                ..
            } => {
                self.status = SubscriptionStatus::Active;
                self.slot_index = Some(*reinsert_slot_index);
                self.total_freeze_duration = self.total_freeze_duration + *frozen_duration;
                self.last_modified_at = *unfrozen_at;
                self.version += 1;
            }
            SubscriptionEvent::ExpirationDateRecalculated { new_expiration, .. } => {
                self.adjusted_expiration_date = *new_expiration;
                self.version += 1;
            }
            SubscriptionEvent::OwnershipTransferInitiated { initiated_at, .. } => {
                self.status = SubscriptionStatus::PendingOwnershipTransfer;
                self.last_modified_at = *initiated_at;
                self.version += 1;
            }
            SubscriptionEvent::OwnershipTransferred {
                to_owner,
                completed_at,
                new_queue_id,
                slot_reallocation,
                ..
            } => {
                self.status = SubscriptionStatus::Active;
                self.owner_id = *to_owner;
                self.queue_id = *new_queue_id;
                self.slot_index = Some(slot_reallocation.inserted_at_slot);
                self.last_modified_at = *completed_at;
                self.version += 1;
            }
            SubscriptionEvent::SubscriptionCancelled {
                cancelled_at,
                immediate,
                ..
            } => {
                if *immediate {
                    self.status = SubscriptionStatus::Cancelled;
                } else {
                    self.status = SubscriptionStatus::PendingCancellation;
                }
                self.cancelled_at = Some(*cancelled_at);
                self.slot_index = None;
                self.last_modified_at = *cancelled_at;
                self.version += 1;
            }
            SubscriptionEvent::SubscriptionSuspended { suspended_at, .. } => {
                self.status = SubscriptionStatus::Suspended;
                self.suspended_at = Some(*suspended_at);
                self.last_modified_at = *suspended_at;
                self.version += 1;
            }
            SubscriptionEvent::SubscriptionReactivated {
                reactivated_at,
                reactivated_by,
                ..
            } => {
                self.status = SubscriptionStatus::Active;
                self.suspended_at = None;
                self.cancelled_at = None;
                self.last_modified_at = *reactivated_at;
                self.last_modified_by = Some(*reactivated_by);
                self.version += 1;
            }
            SubscriptionEvent::BillingCycleProcessed {
                cycle_end, success, ..
            } => {
                if *success {
                    self.billing.cycle_start = *cycle_end;
                    self.billing.cycle_end = *cycle_end + Duration::days(30);
                    self.billing.last_payment_failed = false;
                } else {
                    self.billing.last_payment_failed = true;
                }
                self.version += 1;
            }
            SubscriptionEvent::TrialStarted { trial_end, .. } => {
                self.status = SubscriptionStatus::Trial;
                self.trial_info = Some(TrialInfo {
                    trial_start: Utc::now(),
                    trial_end: *trial_end,
                    trial_paused: false,
                    trial_pause_start: None,
                    converted_to_paid: false,
                });
                self.version += 1;
            }
            SubscriptionEvent::TrialConverted { converted_at, .. } => {
                self.status = SubscriptionStatus::Active;
                if let Some(ref mut trial) = self.trial_info {
                    trial.converted_to_paid = true;
                }
                self.last_modified_at = *converted_at;
                self.version += 1;
            }
            SubscriptionEvent::CreditApplied { amount_cents, .. } => {
                self.billing.credits_cents += amount_cents;
                self.version += 1;
            }
            SubscriptionEvent::RefundIssued { .. } => {
                self.version += 1;
            }
            SubscriptionEvent::PlanChanged {
                new_plan_id,
                effective_at,
                ..
            } => {
                self.plan_id = *new_plan_id;
                self.last_modified_at = *effective_at;
                self.version += 1;
            }
            SubscriptionEvent::SlotShifted { new_slot, .. } => {
                self.slot_index = Some(*new_slot);
                self.version += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_freeze_active_subscription() {
        let id = Uuid::new_v4();
        let owner = Uuid::new_v4();
        let plan = Uuid::new_v4();
        let queue = Uuid::new_v4();
        let term = Duration::days(30);
        let slot = Some(5);

        let mut sub = Subscription::new(id, owner, plan, queue, term, slot);

        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.slot_index, Some(5));

        let events = sub
            .freeze(owner, "vacation".to_string())
            .expect("Should succeed");
        assert_eq!(events.len(), 1);

        if let SubscriptionEvent::SubscriptionFrozen {
            subscription_id,
            original_slot_index,
            ..
        } = &events[0]
        {
            assert_eq!(*subscription_id, id);
            assert_eq!(*original_slot_index, Some(5));
        } else {
            panic!("Wrong event type");
        }

        sub.apply(&events[0]);

        assert_eq!(sub.status, SubscriptionStatus::Frozen);
        assert_eq!(sub.slot_index, None);
    }

    #[test]
    fn test_unfreeze_subscription() {
        let id = Uuid::new_v4();
        let owner = Uuid::new_v4();
        let plan = Uuid::new_v4();
        let queue = Uuid::new_v4();
        let term = Duration::days(30);
        let slot = Some(5);

        let mut sub = Subscription::new(id, owner, plan, queue, term, slot);

        let freeze_events = sub.freeze(owner, "vacation".to_string()).unwrap();
        sub.apply(&freeze_events[0]);

        let reinsert_slot = 5;
        let unfreeze_events = sub.unfreeze(owner, reinsert_slot).expect("Should unfreeze");

        assert_eq!(unfreeze_events.len(), 2);

        for e in &unfreeze_events {
            sub.apply(e);
        }

        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.slot_index, Some(reinsert_slot));
        assert!(sub.adjusted_expiration_date >= sub.original_expiration_date);
    }

    #[test]
    fn test_transfer_active_subscription() {
        let id = Uuid::new_v4();
        let owner = Uuid::new_v4();
        let plan = Uuid::new_v4();
        let queue = Uuid::new_v4();
        let term = Duration::days(30);
        let slot = Some(5);

        let mut sub = Subscription::new(id, owner, plan, queue, term, slot);
        let new_owner = Uuid::new_v4();

        let init_events = sub.initiate_transfer(new_owner, true).expect("initiate");
        assert_eq!(init_events.len(), 1);
        sub.apply(&init_events[0]);
        assert_eq!(sub.status, SubscriptionStatus::PendingOwnershipTransfer);

        let new_queue = Uuid::new_v4();
        let new_slot = 1;
        let complete_events = sub
            .complete_transfer(new_owner, new_queue, new_slot)
            .expect("complete");
        assert_eq!(complete_events.len(), 1);
        sub.apply(&complete_events[0]);

        assert_eq!(sub.status, SubscriptionStatus::Active);
        assert_eq!(sub.owner_id, new_owner);
        assert_eq!(sub.queue_id, new_queue);
        assert_eq!(sub.slot_index, Some(new_slot));
    }

    #[test]
    fn test_cancel_subscription() {
        let mut sub = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Duration::days(30),
            Some(1),
        );

        let events = sub
            .cancel(Uuid::new_v4(), "user request".to_string(), true)
            .unwrap();
        sub.apply(&events[0]);

        assert_eq!(sub.status, SubscriptionStatus::Cancelled);
        assert!(sub.cancelled_at.is_some());
    }

    #[test]
    fn test_suspend_subscription() {
        let mut sub = Subscription::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Duration::days(30),
            Some(1),
        );

        let events = sub.suspend("payment failed".to_string()).unwrap();
        sub.apply(&events[0]);

        assert_eq!(sub.status, SubscriptionStatus::Suspended);
    }

    #[test]
    fn test_trial_subscription() {
        let sub = Subscription::new_trial(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            14,
            Some(1),
        );

        assert_eq!(sub.status, SubscriptionStatus::Trial);
        assert!(sub.trial_info.is_some());
    }
}
