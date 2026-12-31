use chrono::{Days, NaiveDate, TimeDelta};
use foundation::fault::Fault;
use futures::future::join_all;
use futures::stream::BoxStream;
use futures::{FutureExt, StreamExt};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};
use todos::model::TodoChange;

use crate::clients::changes::{Change, Part, Row, Rows, added_id_pure, operation_pure, rows_pure};
use crate::clients::execute::execute;
use crate::cluster::{COPIES, Cluster, Place};
use crate::engine::random::Random;
use crate::engine::world::Group;

const OPEN_LISTS_MAX: usize = 3;
const REFRESH_ROUNDS_MAX: u32 = 20;
const BURST_MAX: u64 = 4;
const EVENTS_MAX: u32 = 1000;

struct Heard {
    version: i32,
    parts: Option<Vec<Part>>,
}

struct Connection {
    copy: usize,
    group: Group,
    events: BoxStream<'static, Heard>,
}

#[derive(Clone, Debug)]
struct Loaded {
    version: i32,
    rows: Rows,
}

#[derive(Default)]
struct Record {
    accepted: BTreeSet<(Place, i32)>,
    refused: BTreeSet<String>,
    views: BTreeMap<(Part, i32), Rows>,
}

#[derive(Clone, Default)]
pub struct Account(Arc<Mutex<Record>>);

impl Account {
    fn record(&self) -> MutexGuard<'_, Record> {
        self.0.lock().expect("a panic ends the process")
    }

    fn check_view(&self, part: Part, loaded: &Loaded) {
        let mut record = self.record();
        let key = (part, loaded.version);
        let rows = record
            .views
            .entry(key)
            .or_insert_with(|| loaded.rows.clone());
        assert!(
            *rows == loaded.rows,
            "{part:?} differs at version {}\n{rows:?}\n{:?}",
            loaded.version,
            loaded.rows
        );
    }

    pub fn check_refused(&self, cluster: &Cluster) {
        let databases = &cluster.databases;
        let todos = databases.todos.committed();
        let lists = databases.lists.committed();
        let routines = databases.routines.committed();
        let texts = todos.todos.values().map(|(_, todo)| &todo.text);
        let texts = texts.chain(lists.lists.values().map(|list| &list.name));
        let texts = texts.chain(lists.items.values().map(|item| &item.text));
        let texts = texts.chain(routines.routines.values().map(|item| &item.name));
        let mut texts = texts.chain(routines.steps.values().map(|step| &step.text));
        let refused = &self.record().refused;
        assert!(
            !texts.any(|text| refused.contains(text)),
            "a refused change was applied"
        );
    }
}

pub struct Device {
    cluster: Arc<Cluster>,
    account: Account,
    random: Random,
    name: String,
    user_id: i32,
    place: Place,
    connection: Option<Connection>,
    parts: BTreeMap<Part, Option<Loaded>>,
    due: BTreeSet<Part>,
    newest: i32,
    changes_made: u32,
}

fn heard_pure(place: Place, version: i32, id: Option<i32>) -> Heard {
    let parts = id.map(|id| match place {
        Place::Lists => vec![Part::Lists, Part::List(id)],
        _ => vec![Part::Routines, Part::Routine(id)],
    });
    Heard { version, parts }
}

fn list_part_pure(whole: Part, id: i32) -> Option<Part> {
    match whole {
        Part::Lists => Some(Part::List(id)),
        Part::Routines => Some(Part::Routine(id)),
        _ => None,
    }
}

async fn read(cluster: &Arc<Cluster>, user_id: i32, part: Part) -> Result<Loaded, Fault> {
    let reply = execute(cluster, user_id, part.read_pure()).await?;
    let (rows, version) = rows_pure(reply);
    Ok(Loaded { version, rows })
}

impl Device {
    pub fn new(
        cluster: &Arc<Cluster>,
        account: &Account,
        random: Random,
        user_id: i32,
        (place, number): (Place, u32),
    ) -> Self {
        assert!(place != Place::Identity);
        Self {
            cluster: Arc::clone(cluster),
            account: account.clone(),
            random,
            name: format!("{place:?} device {number}"),
            user_id,
            place,
            connection: None,
            parts: BTreeMap::new(),
            due: BTreeSet::new(),
            newest: 0,
            changes_made: 0,
        }
    }

    fn group(&self, copy: usize) -> Option<Group> {
        let instances = &self.cluster.instances;
        match self.place {
            Place::Todos => instances.todos.group(copy),
            Place::Lists => instances.lists.group(copy),
            _ => instances.routines.group(copy),
        }
    }

    fn subscribe(&self, copy: usize) -> Option<BoxStream<'static, Heard>> {
        let instances = &self.cluster.instances;
        let user_id = self.user_id;
        Some(match self.place {
            Place::Todos => {
                let events = instances.todos.get(copy)?.hub.subscribe(user_id).ok()?;
                let heard = |event: todos::model::TodoEvent| Heard {
                    version: event.version,
                    parts: match event.change {
                        TodoChange::Todos(dates) => {
                            Some(dates.into_iter().map(Part::Day).collect())
                        }
                        TodoChange::Recurring => None,
                    },
                };
                events.map(heard).boxed()
            }
            Place::Lists => {
                let events = instances.lists.get(copy)?.hub.subscribe(user_id).ok()?;
                let heard = |event: lists::model::ListEvent| {
                    heard_pure(Place::Lists, event.version, event.list_id)
                };
                events.map(heard).boxed()
            }
            _ => {
                let events = instances.routines.get(copy)?.hub.subscribe(user_id).ok()?;
                let heard = |event: routines::model::RoutineEvent| {
                    heard_pure(Place::Routines, event.version, event.routine_id)
                };
                events.map(heard).boxed()
            }
        })
    }

    fn connect(&mut self) {
        let is_connected = self
            .connection
            .as_ref()
            .is_some_and(|connection| self.group(connection.copy) == Some(connection.group));
        if is_connected {
            return;
        }
        let copies = usize::try_from(COPIES).expect("copies are few");
        let copy = self.random.index(copies);
        self.connection = self
            .group(copy)
            .zip(self.subscribe(copy))
            .map(|(group, events)| Connection {
                copy,
                group,
                events,
            });
        if self.connection.is_some() {
            self.due = self.parts.keys().copied().collect();
        }
    }

    fn open_days(&mut self) {
        let today = self.cluster.world.state().now.date_naive();
        let days: BTreeSet<Part> = (0..4)
            .map(|offset| Part::Day(today - Days::new(1) + Days::new(offset)))
            .collect();
        self.open(&days);
    }

    fn open(&mut self, wanted: &BTreeSet<Part>) {
        self.parts.retain(|part, _| wanted.contains(part));
        self.due.retain(|part| wanted.contains(part));
        for part in wanted {
            self.parts.entry(*part).or_insert(None);
        }
    }

    fn open_parts(&mut self) {
        let whole = match self.place {
            Place::Todos => return self.open_days(),
            Place::Lists => Part::Lists,
            _ => Part::Routines,
        };
        let loaded = self.parts.get(&whole).and_then(Option::as_ref);
        let ids = loaded.map(|loaded| loaded.rows.keys().copied().collect::<Vec<i32>>());
        let ids = ids.unwrap_or_default().into_iter().take(OPEN_LISTS_MAX);
        let mut wanted: BTreeSet<Part> = ids.filter_map(|id| list_part_pure(whole, id)).collect();
        wanted.insert(whole);
        self.open(&wanted);
    }

    fn hear(&mut self, heard: &Heard) {
        self.newest = self.newest.max(heard.version);
        for (part, loaded) in &mut self.parts {
            let is_named = heard
                .parts
                .as_ref()
                .is_none_or(|parts| parts.contains(part));
            let Some(loaded) = loaded else { continue };
            if !is_named && loaded.version + 1 == heard.version {
                loaded.version = heard.version;
                self.account.check_view(*part, loaded);
            }
        }
    }

    fn drain(&mut self) {
        for _ in 0..EVENTS_MAX {
            let Some(connection) = &mut self.connection else {
                return;
            };
            match connection.events.next().now_or_never() {
                None => return,
                Some(None) => self.connection = None,
                Some(Some(heard)) => self.hear(&heard),
            }
        }
        panic!("a device received more events than anyone sent");
    }

    fn take(&mut self, part: Part, read: Loaded) {
        self.newest = self.newest.max(read.version);
        self.account.check_view(part, &read);
        if let Some(loaded) = self.parts.get(&part).and_then(Option::as_ref) {
            assert!(read.version >= loaded.version, "{part:?} went back in time");
            let is_same = read.version > loaded.version || read.rows == loaded.rows;
            assert!(is_same, "{part:?} was predicted wrongly");
        }
        self.due.remove(&part);
        self.parts.insert(part, Some(read));
    }

    fn behind(&self) -> Vec<Part> {
        let is_behind = |(part, loaded): &(&Part, &Option<Loaded>)| {
            self.due.contains(part)
                || loaded
                    .as_ref()
                    .is_none_or(|loaded| loaded.version < self.newest)
        };
        let parts = self.parts.iter().filter(is_behind);
        parts.map(|(part, _)| *part).collect()
    }

    async fn refresh(&mut self) -> bool {
        for _ in 0..REFRESH_ROUNDS_MAX {
            self.open_parts();
            let behind = self.behind();
            if behind.is_empty() {
                return true;
            }
            let (cluster, user_id) = (Arc::clone(&self.cluster), self.user_id);
            let reads = behind.iter().map(|part| read(&cluster, user_id, *part));
            let reads = join_all(reads).await;
            let mut is_failed = false;
            for (part, read) in behind.into_iter().zip(reads) {
                match read {
                    Ok(read) => self.take(part, read),
                    Err(Fault::Rejected(_)) => {
                        self.parts.remove(&part);
                        self.due.insert(Part::Lists);
                        self.due.insert(Part::Routines);
                    }
                    Err(_) => is_failed = true,
                }
            }
            if is_failed {
                self.cluster.world.sleep_for(TimeDelta::seconds(1)).await;
            }
        }
        false
    }

    fn random_change(&mut self) -> Option<Change> {
        self.changes_made += 1;
        let text = format!("{} change {}", self.name, self.changes_made);
        let parts: Vec<Part> = self.parts.keys().copied().collect();
        let part = *self.random.pick(&parts);
        let rows = &self.parts[&part].as_ref()?.rows;
        let ids: Vec<i32> = rows.keys().copied().collect();
        if ids.is_empty() || self.random.chance(35) {
            return Some(Change::Add(part, text));
        }
        let id = *self.random.pick(&ids);
        Some(match self.random.below(10) {
            0..=2 => Change::Edit(part, id, text),
            3..=7 if part == Part::Lists => Change::Edit(part, id, text),
            3..=5 => Change::Finish(part, id, !rows[&id].is_done),
            6..=7 => Change::Move(part, id, *self.random.pick(&parts)),
            _ => Change::Remove(part, id),
        })
    }

    fn adopt(&mut self, change: &Change, id: Option<i32>, version: i32) {
        for loaded in self.parts.values_mut().flatten() {
            loaded.version = version;
        }
        self.newest = version;
        let (part, row) = match change {
            Change::Add(part, text) => {
                let id = id.expect("adding answers with an id");
                (part, Some((id, Row::new(text))))
            }
            Change::Edit(part, id, text) => {
                let mut row = self.row(*part, *id).clone();
                row.text.clone_from(text);
                (part, Some((*id, row)))
            }
            Change::Finish(part, id, is_done) => {
                let mut row = self.row(*part, *id).clone();
                row.is_done = *is_done && part.is_finishable_pure();
                (part, Some((*id, row)))
            }
            Change::Move(part, id, target) if part.is_day_pure() => {
                let row = self.row(*part, *id).clone();
                self.rows(*part).remove(id);
                (target, Some((*id, row)))
            }
            Change::Move(part, ..) => (part, None),
            Change::Remove(part, id) => {
                self.rows(*part).remove(id);
                (part, None)
            }
        };
        if let Some((id, row)) = row {
            self.rows(*part).insert(id, row);
        }
        self.open_parts();
        for (part, loaded) in &self.parts {
            if let Some(loaded) = loaded {
                self.account.check_view(*part, loaded);
            }
        }
    }

    fn row(&self, part: Part, id: i32) -> &Row {
        &self.parts[&part].as_ref().expect("it is loaded").rows[&id]
    }

    fn rows(&mut self, part: Part) -> &mut Rows {
        let loaded = self.parts.get_mut(&part).and_then(Option::as_mut);
        &mut loaded.expect("it is loaded").rows
    }

    async fn change(&mut self) -> bool {
        let versions = self
            .parts
            .values()
            .map(|loaded| loaded.as_ref().map(|item| item.version));
        let Some(versions) = versions.collect::<Option<BTreeSet<i32>>>() else {
            return false;
        };
        let (Some(change), true) = (self.random_change(), self.due.is_empty()) else {
            return false;
        };
        let version = versions.first().expect("a part is always open") + 1;
        let operation = operation_pure(&change, version);
        let world = Arc::clone(&self.cluster.world);
        let outcome = execute(&self.cluster, self.user_id, operation).await;
        world.record(|| format!("{} {version} {change:?} {outcome:?}", self.name));
        match outcome {
            Ok(reply) => {
                world.count("device change accepted");
                assert!(
                    versions.len() == 1,
                    "a change was accepted from an old view"
                );
                let is_first = self.account.record().accepted.insert((self.place, version));
                assert!(is_first, "one version was accepted twice");
                self.adopt(&change, added_id_pure(&reply), version);
                true
            }
            Err(Fault::Conflict) => {
                world.count("device change refused");
                if let Some(text) = change.text_pure() {
                    self.account.record().refused.insert(text.to_owned());
                }
                self.due = self.parts.keys().copied().collect();
                false
            }
            Err(Fault::Internal(_)) => {
                world.count("device change unknown");
                self.due = self.parts.keys().copied().collect();
                false
            }
            Err(fault) => panic!("{} was rejected: {fault:?}", self.name),
        }
    }

    async fn wait(&mut self) {
        let world = Arc::clone(&self.cluster.world);
        let delay = match self.random.below(100) {
            0..=69 => TimeDelta::microseconds(self.random.between(0, 3_000_000)),
            70..=89 => TimeDelta::seconds(self.random.between(3, 600)),
            _ => TimeDelta::hours(self.random.between(1, 30)),
        };
        world.sleep_for(delay).await;
    }

    pub async fn live(&mut self, steps: u32) {
        for _ in 0..steps {
            self.wait().await;
            if self.random.chance(5) {
                self.connection = None;
                self.wait().await;
            }
            self.connect();
            self.drain();
            if self.random.chance(90) {
                self.refresh().await;
            }
            for _ in 0..self.random.below(BURST_MAX + 1) {
                if self.parts.is_empty() || !self.change().await {
                    break;
                }
            }
            if self.random.chance(50) {
                self.due = self.parts.keys().copied().collect();
            }
        }
    }

    pub async fn catch_up(&mut self) {
        self.connect();
        self.drain();
        assert!(self.refresh().await, "a calm device did not catch up");
    }

    pub async fn check_current(&mut self) {
        for (part, loaded) in &self.parts {
            let loaded = loaded.as_ref().expect("it caught up");
            let read = read(&self.cluster, self.user_id, *part).await;
            let read = read.expect("a calm read succeeds");
            assert!(read.version == loaded.version, "{part:?} is behind");
            assert!(read.rows == loaded.rows, "{part:?} is wrong");
        }
    }
}

pub fn is_near_midnight_pure(now: chrono::DateTime<chrono::Utc>) -> bool {
    let tomorrow: NaiveDate = (now + TimeDelta::minutes(5)).date_naive();
    tomorrow != now.date_naive()
}
