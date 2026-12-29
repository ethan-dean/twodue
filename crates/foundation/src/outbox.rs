use async_trait::async_trait;
use std::time::Duration;

use crate::fault::Fault;
use crate::ports::EventPublisher;

pub const RELAY_EVENTS_MAX: u32 = 100;
pub const RELAY_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboxEvent {
    pub id: i64,
    pub user_id: i32,
    pub payload: String,
}

#[async_trait]
pub trait OutboxStore: Send + Sync {
    async fn claim(&self, events_max: u32) -> Result<Box<dyn OutboxClaim>, Fault>;
}

#[async_trait]
pub trait OutboxClaim: Send {
    fn events(&self) -> &[OutboxEvent];
    async fn remove_published(self: Box<Self>) -> Result<(), Fault>;
}

pub async fn relay_batch(
    store: &dyn OutboxStore,
    publisher: &dyn EventPublisher,
) -> Result<u32, Fault> {
    let claim = store.claim(RELAY_EVENTS_MAX).await?;
    let count = u32::try_from(claim.events().len()).expect("claims are bounded");
    assert!(count <= RELAY_EVENTS_MAX);
    if count == 0 {
        return Ok(0);
    }
    for event in claim.events() {
        publisher.publish(event).await?;
    }
    claim.remove_published().await?;
    Ok(count)
}
