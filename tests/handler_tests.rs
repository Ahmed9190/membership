use membership::commands::FreezeSubscription;
use membership::handlers::{CommandHandler, FreezeSubscriptionHandler};
use membership::entities::{Subscription, SubscriptionStatus};
use membership::repository::{PostgresSubscriptionRepository, SubscriptionRepository};
use sqlx::PgPool;
use uuid::Uuid;
use chrono::Utc;

async fn setup_pool() -> PgPool {
    let database_url = "postgres://postgres:password@localhost:5432/membership_db";
    PgPool::connect(database_url).await.expect("Failed to connect to Postgres")
}

async fn create_subscription(pool: &PgPool, status: SubscriptionStatus) -> Subscription {
    let repo = PostgresSubscriptionRepository::new(pool.clone());
    let sub = Subscription::new(
        Uuid::new_v4(),
        Uuid::new_v4(),
        Utc::now() + chrono::Duration::days(30),
    );
    // Force status if needed (default is Active, but let's be explicit if we can, 
    // though Subscription::new sets it to Active. We might need to update it for other statuses)
    if status != SubscriptionStatus::Active {
        let mut sub = sub;
        sub.status = status;
        repo.save(&sub).await.expect("Failed to save subscription");
        return sub;
    }
    repo.save(&sub).await.expect("Failed to save subscription");
    sub
}

#[tokio::test]
async fn test_freeze_subscription_not_found() {
    let pool = setup_pool().await;
    let handler = FreezeSubscriptionHandler;
    
    let command = FreezeSubscription::new(
        Uuid::new_v4(), // Random ID not in DB
        Uuid::new_v4(),
        "Test reason".to_string(),
        Uuid::new_v4(),
    );

    let result = handler.handle(command, &pool).await;

    // Should fail because subscription doesn't exist
    assert!(result.is_err(), "Expected error for non-existent subscription");
    // We might want to check the specific error type later, but for now just error is enough
}

#[tokio::test]
async fn test_freeze_subscription_not_active() {
    let pool = setup_pool().await;
    let handler = FreezeSubscriptionHandler;
    
    // Create a cancelled subscription
    let sub = create_subscription(&pool, SubscriptionStatus::Cancelled).await;

    let command = FreezeSubscription::new(
        sub.id,
        sub.owner_id,
        "Test reason".to_string(),
        Uuid::new_v4(),
    );

    let result = handler.handle(command, &pool).await;

    // Should fail because subscription is not ACTIVE
    assert!(result.is_err(), "Expected error for non-active subscription");
}
