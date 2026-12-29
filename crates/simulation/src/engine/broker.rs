use async_trait::async_trait;
use foundation::fault::Fault;
use foundation::outbox::OutboxEvent;
use foundation::ports::{EventConsumer, EventHandler, EventPublisher};
use foundation::timezones::UserTimezone;
use identity::ports::TimezoneBroadcast;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::engine::signal::Signal;
use crate::engine::world::{Link, World, lost_pure};

pub const SNAPSHOTS: &str = "snapshots";

#[derive(Default)]
struct Stream {
    payloads: Vec<String>,
    event_ids: BTreeSet<i64>,
}

pub struct Broker {
    world: Arc<World>,
    streams: Mutex<BTreeMap<&'static str, Stream>>,
    arrived: Signal,
}

impl Broker {
    pub fn new(world: &Arc<World>) -> Arc<Self> {
        Arc::new(Self {
            world: Arc::clone(world),
            streams: Mutex::new(BTreeMap::new()),
            arrived: Signal::default(),
        })
    }

    fn streams(&self) -> MutexGuard<'_, BTreeMap<&'static str, Stream>> {
        self.streams.lock().expect("a panic ends the process")
    }

    fn count(&self, name: &'static str) -> usize {
        self.streams()
            .get(name)
            .map_or(0, |stream| stream.payloads.len())
    }

    fn payload(&self, name: &'static str, index: usize) -> String {
        self.streams()[name].payloads[index].clone()
    }

    fn append(&self, name: &'static str, event: &OutboxEvent) {
        let mut streams = self.streams();
        let stream = streams.entry(name).or_default();
        if stream.event_ids.insert(event.id) {
            stream.payloads.push(event.payload.clone());
        }
        drop(streams);
        self.arrived.notify();
    }

    pub fn event_ids(&self, name: &'static str) -> BTreeSet<i64> {
        self.streams()
            .get(name)
            .map(|stream| stream.event_ids.clone())
            .unwrap_or_default()
    }

    pub fn wake_consumers(&self) {
        self.arrived.notify();
    }
}

pub struct SimulatedPublisher {
    pub broker: Arc<Broker>,
    pub service: &'static str,
    pub place: u32,
}

#[async_trait]
impl EventPublisher for SimulatedPublisher {
    async fn publish(&self, event: &OutboxEvent) -> Result<(), Fault> {
        let world = &self.broker.world;
        world.pause().await;
        if world.is_cut(Link::Nats(self.place))
            || world.fails("publish lost", |rates| rates.request_lost)
        {
            return Err(lost_pure("NATS did not answer"));
        }
        self.broker.append(self.service, event);
        world.pause().await;
        if world.fails("publish reply lost", |rates| rates.reply_lost) {
            return Err(lost_pure("the NATS acknowledgement was lost"));
        }
        Ok(())
    }
}

pub struct SimulatedConsumer {
    pub broker: Arc<Broker>,
    pub service: &'static str,
    pub place: u32,
    pub is_lossy: bool,
}

impl SimulatedConsumer {
    fn next_batch(&self, start: usize) -> Vec<usize> {
        let end = self.broker.count(self.service);
        let mut batch: Vec<usize> = (start..end).collect();
        let world = &self.broker.world;
        if batch.len() > 1 && world.fails("messages reordered", |rates| rates.message_reordered) {
            let from = world.state().random.index(batch.len());
            let to = world.state().random.index(batch.len());
            batch.swap(from, to);
        }
        batch
    }
}

#[async_trait]
impl EventConsumer for SimulatedConsumer {
    async fn consume(&self, handle: EventHandler<'_>) {
        let world = &self.broker.world;
        let mut next = self.broker.count(self.service);
        loop {
            let link = Link::Nats(self.place);
            let is_ready = || self.broker.count(self.service) > next && !world.is_cut(link);
            self.broker.arrived.wait_until(is_ready).await;
            world.pause().await;
            world.pause().await;
            for index in self.next_batch(next) {
                world.pause().await;
                next = next.max(index + 1);
                if self.is_lossy && world.fails("broadcast lost", |rates| rates.request_lost) {
                    continue;
                }
                let payload = self.broker.payload(self.service, index);
                handle(payload.as_bytes());
                if world.fails("message duplicated", |rates| rates.message_duplicated) {
                    handle(payload.as_bytes());
                }
            }
        }
    }
}

#[async_trait]
impl TimezoneBroadcast for SimulatedPublisher {
    async fn send(&self, timezones: &[UserTimezone]) -> Result<(), Fault> {
        self.broker.world.pause().await;
        if self.broker.world.is_cut(Link::Nats(self.place)) {
            return Err(lost_pure("NATS did not answer"));
        }
        let payload = serde_json::to_string(timezones).expect("timezones serialize");
        self.broker
            .streams()
            .entry(SNAPSHOTS)
            .or_default()
            .payloads
            .push(payload);
        self.broker.arrived.notify();
        Ok(())
    }
}
