use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::time::Duration;

use crate::fault::Fault;
use crate::outbox::OutboxEvent;

#[async_trait]
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
    async fn sleep(&self, duration: Duration);
}

pub trait Entropy: Send + Sync {
    fn fill(&self, bytes: &mut [u8]);
}

#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: &OutboxEvent) -> Result<(), Fault>;
}

pub type EventHandler<'handler> = &'handler (dyn Fn(&[u8]) + Send + Sync);

#[async_trait]
pub trait EventConsumer: Send + Sync {
    async fn consume(&self, handle: EventHandler<'_>);
}
