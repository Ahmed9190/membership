use membership::entities::Subscription;
use uuid::Uuid;
use chrono::Utc;

fn main() {
    let owner_id = Uuid::new_v4();
    let queue_id = Uuid::new_v4();
    let expiration = Utc::now();
    let sub = Subscription::new(owner_id, queue_id, expiration);
    println!("Created subscription: {:?}", sub);
}
