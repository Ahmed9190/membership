use sqlx::Postgres;
use sqlx::Pool;

pub trait CommandHandler<C> {
    type Output;
    fn handle(&self, command: C, pool: &Pool<Postgres>) -> impl std::future::Future<Output = Result<Self::Output, sqlx::Error>> + Send;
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