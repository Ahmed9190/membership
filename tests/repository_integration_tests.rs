use membership::entities::{Subscription, SubscriptionEvent, SubscriptionStatus};
use membership::repository::{PostgresSubscriptionRepository, SubscriptionRepository};
use sqlx::PgPool;
use uuid::Uuid;
use chrono::Utc;

async fn setup_pool() -> PgPool {
    let database_url = "postgres://postgres:password@localhost:5432/membership_db";
    PgPool::connect(database_url).await.expect("Failed to connect to Postgres")
}

#[tokio::test]
async fn test_save_and_find_by_id() {
    let pool = setup_pool().await;
    let repo = PostgresSubscriptionRepository::new(pool);

    let subscription = Subscription::new(
        Uuid::new_v4(),
        Uuid::new_v4(),
        Utc::now() + chrono::Duration::days(30),
    );

    // Save
    repo.save(&subscription).await.expect("Failed to save subscription");

    // Find
    let found = repo.find_by_id(subscription.id).await.expect("Failed to find subscription")
        .expect("Subscription not found");

    assert_eq!(found.id, subscription.id);
    assert_eq!(found.owner_id, subscription.owner_id);
    assert_eq!(found.status, subscription.status);
    assert_eq!(found.version, subscription.version);
}

#[tokio::test]
async fn test_optimistic_locking() {
    let pool = setup_pool().await;
    let repo = PostgresSubscriptionRepository::new(pool);

    let mut subscription = Subscription::new(
        Uuid::new_v4(),
        Uuid::new_v4(),
        Utc::now() + chrono::Duration::days(30),
    );

    // Initial save (v1)
    repo.save(&subscription).await.expect("Initial save failed");

    // Update to v2
    subscription.version = 2;
    subscription.status = SubscriptionStatus::Cancelled;
    repo.save(&subscription).await.expect("Update to v2 failed");

    // Try to update with v1 again (should be ignored by the WHERE clause in the query)
    let mut old_sub = subscription.clone();
    old_sub.version = 1;
    old_sub.status = SubscriptionStatus::Active;
    repo.save(&old_sub).await.expect("Save with old version should not error, but should be ignored");

    // Verify it's still v2 and Cancelled
    let found = repo.find_by_id(subscription.id).await.expect("Failed to find").unwrap();
    assert_eq!(found.version, 2);
    assert_eq!(found.status, SubscriptionStatus::Cancelled);
}

#[tokio::test]
async fn test_append_event() {
    let pool = setup_pool().await;
    let repo = PostgresSubscriptionRepository::new(pool);

    // Need a subscription for the foreign key
    let sub = Subscription::new(Uuid::new_v4(), Uuid::new_v4(), Utc::now());
    let sub_id = sub.id;
    repo.save(&sub).await.unwrap();

    let event = SubscriptionEvent {
        event_id: Uuid::new_v4(),
        aggregate_id: sub_id,
        event_type: "SubscriptionCreated".to_string(),
        event_data: serde_json::json!({"foo": "bar"}),
        event_version: 1,
        occurred_at: Utc::now(),
        actor_id: Some(Uuid::new_v4()),
        correlation_id: Some(Uuid::new_v4()),
    };

    repo.append_event(&event).await.expect("Failed to append event");
}
