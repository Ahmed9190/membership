use crate::application::commands::{
    FreezeSubscriptionCommand, TransferOwnershipCommand, UnfreezeSubscriptionCommand,
};
use crate::application::handlers::CommandHandler;
use crate::infrastructure::persistence::postgres::PostgresSubscriptionRepository;
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use deadpool_lapin::Pool;
use redis::Client;
use std::sync::Arc;

pub struct AppState {
    pub command_handler: CommandHandler<PostgresSubscriptionRepository>,
    pub redis_client: Client,
    pub rabbit_pool: Pool,
}

pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/subscriptions/freeze", post(freeze_subscription))
        .route("/subscriptions/unfreeze", post(unfreeze_subscription))
        .route("/subscriptions/transfer", post(transfer_ownership))
        .with_state(state)
}

async fn freeze_subscription(
    State(state): State<Arc<AppState>>,
    Json(cmd): Json<FreezeSubscriptionCommand>,
) -> Result<StatusCode, String> {
    state
        .command_handler
        .handle_freeze(cmd)
        .await
        .map_err(|e| e.to_string())?;
    Ok(StatusCode::OK)
}

async fn unfreeze_subscription(
    State(state): State<Arc<AppState>>,
    Json(cmd): Json<UnfreezeSubscriptionCommand>,
) -> Result<StatusCode, String> {
    state
        .command_handler
        .handle_unfreeze(cmd)
        .await
        .map_err(|e| e.to_string())?;
    Ok(StatusCode::OK)
}

async fn transfer_ownership(
    State(state): State<Arc<AppState>>,
    Json(cmd): Json<TransferOwnershipCommand>,
) -> Result<StatusCode, String> {
    state
        .command_handler
        .handle_transfer_ownership(cmd)
        .await
        .map_err(|e| e.to_string())?;
    Ok(StatusCode::OK)
}
