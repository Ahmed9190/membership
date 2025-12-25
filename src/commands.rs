use uuid::Uuid;

/// Command to freeze a subscription.
#[derive(Debug, Clone)]
pub struct FreezeSubscription {
    /// The ID of the subscription to freeze.
    pub subscription_id: Uuid,
    /// The ID of the actor performing the freeze.
    pub actor_id: Uuid,
    /// The reason for freezing the subscription.
    pub reason: String,
    /// A correlation ID to track this operation across services.
    pub correlation_id: Uuid,
}

impl FreezeSubscription {
    pub fn new(subscription_id: Uuid, actor_id: Uuid, reason: String, correlation_id: Uuid) -> Self {
        Self {
            subscription_id,
            actor_id,
            reason,
            correlation_id,
        }
    }
}

/// Command to unfreeze a subscription.
#[derive(Debug, Clone)]
pub struct UnfreezeSubscription {
    /// The ID of the subscription to unfreeze.
    pub subscription_id: Uuid,
    /// The ID of the actor performing the unfreeze.
    pub actor_id: Uuid,
    /// The reason for unfreezing the subscription.
    pub reason: String,
    /// A correlation ID to track this operation across services.
    pub correlation_id: Uuid,
}

impl UnfreezeSubscription {
    pub fn new(subscription_id: Uuid, actor_id: Uuid, reason: String, correlation_id: Uuid) -> Self {
        Self {
            subscription_id,
            actor_id,
            reason,
            correlation_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_freeze_subscription_command() {
        let sub_id = Uuid::new_v4();
        let actor_id = Uuid::new_v4();
        let reason = "Vacation".to_string();
        let correlation_id = Uuid::new_v4();

        let cmd = FreezeSubscription::new(sub_id, actor_id, reason.clone(), correlation_id);

        assert_eq!(cmd.subscription_id, sub_id);
        assert_eq!(cmd.actor_id, actor_id);
        assert_eq!(cmd.reason, reason);
        assert_eq!(cmd.correlation_id, correlation_id);
    }

    #[test]
    fn test_create_unfreeze_subscription_command() {
        let sub_id = Uuid::new_v4();
        let actor_id = Uuid::new_v4();
        let reason = "Back from vacation".to_string();
        let correlation_id = Uuid::new_v4();

        let cmd = UnfreezeSubscription::new(sub_id, actor_id, reason.clone(), correlation_id);

        assert_eq!(cmd.subscription_id, sub_id);
        assert_eq!(cmd.actor_id, actor_id);
        assert_eq!(cmd.reason, reason);
        assert_eq!(cmd.correlation_id, correlation_id);
    }
}
