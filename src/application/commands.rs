use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize, Serialize)]
pub struct FreezeSubscriptionCommand {
    pub subscription_id: Uuid,
    pub actor_id: Uuid,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UnfreezeSubscriptionCommand {
    pub subscription_id: Uuid,
    pub actor_id: Uuid,
    pub policy: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TransferOwnershipCommand {
    pub subscription_id: Uuid,
    pub from_owner_id: Uuid,
    pub to_owner_id: Uuid,
    pub preserve_slot: bool,
    pub correlation_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CancelSubscriptionCommand {
    pub subscription_id: Uuid,
    pub actor_id: Uuid,
    pub reason: String,
    pub immediate: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SuspendSubscriptionCommand {
    pub subscription_id: Uuid,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ReactivateSubscriptionCommand {
    pub subscription_id: Uuid,
    pub actor_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ChangePlanCommand {
    pub subscription_id: Uuid,
    pub new_plan_id: Uuid,
    pub actor_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ApplyCreditCommand {
    pub subscription_id: Uuid,
    pub amount_cents: i64,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct IssueRefundCommand {
    pub subscription_id: Uuid,
    pub amount_cents: i64,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ProcessBillingCycleCommand {
    pub subscription_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ConvertTrialCommand {
    pub subscription_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BulkFreezeCommand {
    pub subscription_ids: Vec<Uuid>,
    pub actor_id: Uuid,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BulkUnfreezeCommand {
    pub subscription_ids: Vec<Uuid>,
    pub actor_id: Uuid,
    pub policy: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BulkTransferCommand {
    pub subscription_ids: Vec<Uuid>,
    pub from_owner_id: Uuid,
    pub to_owner_id: Uuid,
}
