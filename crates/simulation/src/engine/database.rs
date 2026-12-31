use async_trait::async_trait;
use chrono::TimeDelta;
use foundation::fault::Fault;
use foundation::outbox::{OutboxClaim, OutboxEvent, OutboxStore};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::engine::signal::Signal;
use crate::engine::world::{World, lost_pure};

const LOCK_TIMEOUT: TimeDelta = TimeDelta::seconds(4);

pub const CONFLICT: &str = "database conflict";

pub trait Tables: Clone + Default + Send + Sync + 'static {
    fn check(&self);
}

type Write<Data> = Box<dyn Fn(&mut Data) + Send>;

struct Shared<Data> {
    committed: Arc<Data>,
    locks: BTreeSet<i64>,
    outbox: BTreeMap<i64, OutboxEvent>,
    claimed: BTreeSet<i64>,
    history: Vec<OutboxEvent>,
    event_next: i64,
}

pub struct SimulatedDatabase<Data> {
    pub world: Arc<World>,
    pub changed: Signal,
    shared: Mutex<Shared<Data>>,
}

pub struct SimulatedTransaction<Data: Tables> {
    database: Arc<SimulatedDatabase<Data>>,
    view: Arc<Data>,
    writes: Vec<Write<Data>>,
    events: Vec<(i32, String)>,
    lock: Option<i64>,
}

impl<Data: Tables> SimulatedDatabase<Data> {
    pub fn new(world: &Arc<World>) -> Arc<Self> {
        Arc::new(Self {
            world: Arc::clone(world),
            changed: Signal::default(),
            shared: Mutex::new(Shared {
                committed: Arc::new(Data::default()),
                locks: BTreeSet::new(),
                outbox: BTreeMap::new(),
                claimed: BTreeSet::new(),
                history: Vec::new(),
                event_next: 1,
            }),
        })
    }

    fn shared(&self) -> MutexGuard<'_, Shared<Data>> {
        self.shared.lock().expect("a panic ends the process")
    }

    pub fn committed(&self) -> Arc<Data> {
        Arc::clone(&self.shared().committed)
    }

    pub fn history_count(&self) -> usize {
        self.shared().history.len()
    }

    pub fn history_from(&self, start: usize) -> Vec<OutboxEvent> {
        self.shared().history[start..].to_vec()
    }

    pub fn outbox_count(&self) -> usize {
        self.shared().outbox.len()
    }

    async fn step(&self) -> Result<(), Fault> {
        self.world.pause().await;
        if self
            .world
            .fails("database failed", |rates| rates.database_failed)
        {
            let is_conflict = self.world.state().random.chance(30);
            return Err(if is_conflict {
                self.world.count(CONFLICT);
                Fault::Conflict
            } else {
                lost_pure("the database failed")
            });
        }
        Ok(())
    }

    pub async fn begin(
        self: &Arc<Self>,
        lock: Option<i64>,
    ) -> Result<SimulatedTransaction<Data>, Fault> {
        self.step().await?;
        let deadline = self.world.state().now + LOCK_TIMEOUT;
        while let Some(key) = lock {
            if self.shared().locks.insert(key) {
                break;
            }
            self.world.count("lock waited");
            if self.world.state().now > deadline {
                self.world.count(CONFLICT);
                return Err(Fault::Conflict);
            }
            self.world.pause().await;
        }
        Ok(SimulatedTransaction {
            database: Arc::clone(self),
            view: self.committed(),
            writes: Vec::new(),
            events: Vec::new(),
            lock,
        })
    }
}

impl<Data: Tables> SimulatedTransaction<Data> {
    pub fn key(&self) -> i64 {
        self.lock.expect("only write transactions change data")
    }

    pub async fn read<Reply>(
        &mut self,
        query: impl FnOnce(&Data) -> Reply + Send,
    ) -> Result<Reply, Fault> {
        self.database.step().await?;
        Ok(query(&self.view))
    }

    pub async fn write(
        &mut self,
        change: impl Fn(&mut Data) + Send + 'static,
    ) -> Result<(), Fault> {
        assert!(self.lock.is_some());
        self.database.step().await?;
        change(Arc::make_mut(&mut self.view));
        self.writes.push(Box::new(change));
        Ok(())
    }

    pub fn next_ids(&self, count: usize) -> Vec<i32> {
        assert!(count > 0);
        self.database.world.next_ids(count)
    }

    pub async fn append(&mut self, user_id: i32, payload: String) -> Result<(), Fault> {
        assert!(self.lock.is_some());
        self.database.step().await?;
        self.events.push((user_id, payload));
        Ok(())
    }

    fn apply(&mut self) {
        let mut shared = self.database.shared();
        let mut tables = Data::clone(&shared.committed);
        for write in &self.writes {
            write(&mut tables);
        }
        tables.check();
        shared.committed = Arc::new(tables);
        for (user_id, payload) in std::mem::take(&mut self.events) {
            let event = OutboxEvent {
                id: shared.event_next,
                user_id,
                payload,
            };
            shared.event_next += 1;
            shared.outbox.insert(event.id, event.clone());
            shared.history.push(event);
        }
    }

    pub async fn commit(mut self) -> Result<(), Fault> {
        self.database.step().await?;
        self.apply();
        self.database.changed.notify();
        self.database.world.pause().await;
        if self
            .database
            .world
            .fails("commit unknown", |rates| rates.commit_unknown)
        {
            return Err(lost_pure("the commit reply was lost"));
        }
        Ok(())
    }
}

impl<Data: Tables> Drop for SimulatedTransaction<Data> {
    fn drop(&mut self) {
        if let Some(key) = self.lock {
            assert!(self.database.shared().locks.remove(&key));
        }
    }
}

struct SimulatedClaim<Data: Tables> {
    database: Arc<SimulatedDatabase<Data>>,
    events: Vec<OutboxEvent>,
}

pub struct SimulatedOutbox<Data>(pub Arc<SimulatedDatabase<Data>>);

#[async_trait]
impl<Data: Tables> OutboxStore for SimulatedOutbox<Data> {
    async fn claim(&self, events_max: u32) -> Result<Box<dyn OutboxClaim>, Fault> {
        self.0.step().await?;
        let mut shared = self.0.shared();
        let events_max = usize::try_from(events_max).expect("limit fits in usize");
        let free = shared
            .outbox
            .values()
            .filter(|event| !shared.claimed.contains(&event.id));
        let events: Vec<OutboxEvent> = free.take(events_max).cloned().collect();
        shared.claimed.extend(events.iter().map(|event| event.id));
        drop(shared);
        Ok(Box::new(SimulatedClaim {
            database: Arc::clone(&self.0),
            events,
        }))
    }
}

#[async_trait]
impl<Data: Tables> OutboxClaim for SimulatedClaim<Data> {
    fn events(&self) -> &[OutboxEvent] {
        &self.events
    }

    async fn remove_published(self: Box<Self>) -> Result<(), Fault> {
        self.database.step().await?;
        let mut shared = self.database.shared();
        for event in &self.events {
            assert!(shared.outbox.remove(&event.id).is_some());
        }
        Ok(())
    }
}

impl<Data: Tables> Drop for SimulatedClaim<Data> {
    fn drop(&mut self) {
        let mut shared = self.database.shared();
        for event in &self.events {
            assert!(shared.claimed.remove(&event.id));
        }
    }
}
