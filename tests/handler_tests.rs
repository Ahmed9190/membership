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

async fn create_subscription_with_details(
    pool: &PgPool,
    queue_id: Uuid,
    owner_id: Uuid,
    slot_index: Option<i32>,
    status: SubscriptionStatus
) -> Subscription {
    let repo = PostgresSubscriptionRepository::new(pool.clone());
    let mut sub = Subscription::new(
        owner_id,
        queue_id,
        Utc::now() + chrono::Duration::days(30),
    );
    sub.status = status;
    sub.slot_index = slot_index;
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

#[tokio::test]
async fn test_freeze_subscription_permission_denied() {
    let pool = setup_pool().await;
    let handler = FreezeSubscriptionHandler;
    
    let sub = create_subscription(&pool, SubscriptionStatus::Active).await;
    let wrong_actor = Uuid::new_v4();

    let command = FreezeSubscription::new(
        sub.id,
        wrong_actor,
        "Malicious freeze".to_string(),
        Uuid::new_v4(),
    );

    let result = handler.handle(command, &pool).await;

    assert!(result.is_err(), "Expected error for permission denied");
}

#[tokio::test]
async fn test_freeze_subscription_transactional() {
    let pool = setup_pool().await;
    let handler = FreezeSubscriptionHandler;
    let repo = PostgresSubscriptionRepository::new(pool.clone());
    
    let queue_id = Uuid::new_v4();
    let owner_id = Uuid::new_v4();
    
    // Setup: Create 3 subscriptions in a queue
    // Sub 1: Active, Slot 1 (Target to freeze)
    let sub1 = create_subscription_with_details(&pool, queue_id, owner_id, Some(1), SubscriptionStatus::Active).await;
    // Sub 2: Active, Slot 2
    let sub2 = create_subscription_with_details(&pool, queue_id, owner_id, Some(2), SubscriptionStatus::Active).await;
    // Sub 3: Active, Slot 3
    let sub3 = create_subscription_with_details(&pool, queue_id, owner_id, Some(3), SubscriptionStatus::Active).await;

    let command = FreezeSubscription::new(
        sub1.id,
        owner_id,
        "Vacation".to_string(),
        Uuid::new_v4(),
    );

    // Action: Execute freeze command
    handler.handle(command.clone(), &pool).await.expect("Freeze command failed");

    // Assert: Sub 1 Status is FROZEN
    let updated_sub1 = repo.find_by_id(sub1.id).await.unwrap().unwrap();
    assert_eq!(updated_sub1.status, SubscriptionStatus::Frozen);

    // Assert: Slot indices for subsequent subs are decremented
    // Sub 2 should move to Slot 1
    let updated_sub2 = repo.find_by_id(sub2.id).await.unwrap().unwrap();
    assert_eq!(updated_sub2.slot_index, Some(1));

    // Sub 3 should move to Slot 2
    let updated_sub3 = repo.find_by_id(sub3.id).await.unwrap().unwrap();
    assert_eq!(updated_sub3.slot_index, Some(2));
    
    // Assert: Events persisted in `subscription_events`
    let events = sqlx::query!("SELECT * FROM subscription_events WHERE aggregate_id = $1", sub1.id)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!events.is_empty(), "Should have events for sub1");
    assert!(events.iter().any(|e| e.event_type == "SubscriptionFrozen"));

    // Assert: Events persisted in `outbox`
    let outbox_entries = sqlx::query!("SELECT * FROM outbox WHERE event_type = $1", "SubscriptionFrozen")
        .fetch_all(&pool)
        .await
        .unwrap();
    
    // Filter by our command's correlation id implies we need to check payload or link back, 
    // but here we can just check if we find at least one that matches our event id.
    // For simplicity, just check count > 0 and maybe payload contains reason
    assert!(!outbox_entries.is_empty(), "Outbox should contain SubscriptionFrozen event");
    
    // Assert SlotsShifted event (Queue aggregate)
    let queue_events = sqlx::query!("SELECT * FROM subscription_events WHERE aggregate_id = $1 AND event_type = 'SlotsShifted'", queue_id)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!queue_events.is_empty(), "Should have SlotsShifted event for queue");
}

