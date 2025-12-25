use sqlx::Postgres;
use sqlx::Pool;
use crate::commands::FreezeSubscription;
use crate::repository::{PostgresSubscriptionRepository, SubscriptionRepository};
use crate::entities::SubscriptionStatus;

pub trait CommandHandler<C> {
    type Output;
    fn handle(&self, command: C, pool: &Pool<Postgres>) -> impl std::future::Future<Output = Result<Self::Output, sqlx::Error>> + Send;
}

pub struct FreezeSubscriptionHandler;

impl CommandHandler<FreezeSubscription> for FreezeSubscriptionHandler {
    type Output = ();

    async fn handle(&self, command: FreezeSubscription, pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
        let repo = PostgresSubscriptionRepository::new(pool.clone());
        
        let subscription = repo.find_by_id(command.subscription_id).await?;
        
        match subscription {
            Some(sub) => {
                if sub.status != SubscriptionStatus::Active {
                    // For now, just return a generic sqlx error or custom error. 
                    // Since the trait returns sqlx::Error, we'll map it to that for now.
                    // Ideally we should have a DomainError.
                    return Err(sqlx::Error::Protocol(format!("Subscription {} is not active", sub.id).into()));
                }
                Ok(())
            },
            None => {
                Err(sqlx::Error::RowNotFound)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::FreezeSubscription;

    struct MockHandler;

    impl CommandHandler<FreezeSubscription> for MockHandler {
        type Output = ();
        async fn handle(&self, _command: FreezeSubscription, _pool: &Pool<Postgres>) -> Result<Self::Output, sqlx::Error> {
            Ok(())
        }
    }

    #[test]
    fn test_handler_trait_compilation() {
        // This test ensures the trait can be implemented as expected.
        let _handler = MockHandler;
    }
}
