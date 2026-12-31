use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use foundation::fault::Fault;
use foundation::ports::{Clock, Entropy};
use futures::future::BoxFuture;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use crate::engine::random::{Random, mix_pure};

pub type Group = u32;
pub const CLIENTS: Group = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Link {
    Nats(u32),
    Services(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct FaultRates {
    pub request_lost: u64,
    pub reply_lost: u64,
    pub database_failed: u64,
    pub commit_unknown: u64,
    pub email_failed: u64,
    pub message_duplicated: u64,
    pub message_reordered: u64,
    pub delay_ms_max: i64,
}

pub const NO_FAULTS: FaultRates = FaultRates {
    request_lost: 0,
    reply_lost: 0,
    database_failed: 0,
    commit_unknown: 0,
    email_failed: 0,
    message_duplicated: 0,
    message_reordered: 0,
    delay_ms_max: 5,
};

pub struct WorldState {
    pub now: DateTime<Utc>,
    pub random: Random,
    pub rates: FaultRates,
    pub partitions: BTreeSet<Link>,
    pub counts: BTreeMap<String, u64>,
    pub(super) timers: BTreeMap<(DateTime<Utc>, u64), Waker>,
    pub(super) spawned: Vec<(Group, BoxFuture<'static, ()>)>,
    pub(super) killed: Vec<Group>,
    pub(super) finished: bool,
    pub id_next: i32,
    timer_next: u64,
    group_next: Group,
    trace: u64,
    is_verbose: bool,
}

pub struct World {
    state: Mutex<WorldState>,
}

impl World {
    pub fn new(seed: u64, now: DateTime<Utc>, is_verbose: bool) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(WorldState {
                now,
                random: Random::new(seed),
                rates: NO_FAULTS,
                partitions: BTreeSet::new(),
                counts: BTreeMap::new(),
                timers: BTreeMap::new(),
                spawned: Vec::new(),
                killed: Vec::new(),
                finished: false,
                id_next: 1,
                timer_next: 0,
                group_next: CLIENTS + 1,
                trace: seed,
                is_verbose,
            }),
        })
    }

    pub fn state(&self) -> MutexGuard<'_, WorldState> {
        self.state.lock().expect("a panic ends the process")
    }

    pub fn spawn(&self, group: Group, future: impl Future<Output = ()> + Send + 'static) {
        self.state().spawned.push((group, Box::pin(future)));
    }

    pub fn new_group(&self) -> Group {
        let mut state = self.state();
        state.group_next += 1;
        state.group_next - 1
    }

    pub fn next_ids(&self, count: usize) -> Vec<i32> {
        let mut state = self.state();
        let first = state.id_next;
        state.id_next += i32::try_from(count).expect("batches are bounded");
        (first..state.id_next).collect()
    }

    pub fn kill(&self, group: Group) {
        assert!(group != CLIENTS);
        self.state().killed.push(group);
    }

    pub fn finish(&self) {
        self.state().finished = true;
    }

    pub fn record(&self, line: impl FnOnce() -> String) {
        let line = line();
        let mut state = self.state();
        let mut trace = state.trace ^ u64::try_from(state.now.timestamp_micros()).expect("recent");
        for byte in line.bytes() {
            trace = trace.wrapping_mul(31).wrapping_add(u64::from(byte));
        }
        state.trace = mix_pure(trace);
        if state.is_verbose {
            println!("{} {line}", state.now);
        }
    }

    pub fn trace(&self) -> u64 {
        self.state().trace
    }

    pub fn count(&self, name: &str) {
        *self.state().counts.entry(name.to_owned()).or_insert(0) += 1;
    }

    pub fn counted(&self, name: &str) -> u64 {
        self.state().counts.get(name).copied().unwrap_or(0)
    }

    pub fn fails(&self, name: &str, rate: impl Fn(&FaultRates) -> u64) -> bool {
        let mut state = self.state();
        let percent = rate(&state.rates);
        let fails = state.random.chance(percent);
        drop(state);
        if fails {
            self.count(name);
            self.record(|| format!("fault: {name}"));
        }
        fails
    }

    pub fn is_cut(&self, link: Link) -> bool {
        self.state().partitions.contains(&link)
    }

    pub async fn pause(&self) {
        let micros = {
            let mut state = self.state();
            let limit = state.rates.delay_ms_max * 1000;
            state.random.between(1, limit)
        };
        self.sleep_for(TimeDelta::microseconds(micros)).await;
    }

    pub async fn sleep_for(&self, delta: TimeDelta) {
        let deadline = self.state().now + delta;
        Sleep {
            world: self,
            deadline,
            is_registered: false,
        }
        .await;
    }

    pub(super) fn add_timer(&self, deadline: DateTime<Utc>, waker: Waker) {
        let mut state = self.state();
        let timer = state.timer_next;
        state.timer_next += 1;
        state.timers.insert((deadline, timer), waker);
    }
}

struct Sleep<'world> {
    world: &'world World,
    deadline: DateTime<Utc>,
    is_registered: bool,
}

impl Future for Sleep<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if self.world.state().now >= self.deadline {
            return Poll::Ready(());
        }
        if !self.is_registered {
            self.is_registered = true;
            self.world.add_timer(self.deadline, context.waker().clone());
        }
        Poll::Pending
    }
}

#[async_trait]
impl Clock for World {
    fn now(&self) -> DateTime<Utc> {
        self.state().now
    }

    async fn sleep(&self, duration: Duration) {
        self.sleep_for(TimeDelta::from_std(duration).expect("sleeps are short"))
            .await;
    }
}

impl Entropy for World {
    fn fill(&self, bytes: &mut [u8]) {
        let mut state = self.state();
        for byte in bytes {
            *byte = u8::try_from(state.random.below(256)).expect("a byte");
        }
    }
}

pub fn lost_pure(what: &str) -> Fault {
    Fault::internal_pure(format!("simulated: {what}"))
}
