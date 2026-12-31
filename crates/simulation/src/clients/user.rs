use chrono::{DateTime, Days, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use foundation::outbox::OutboxEvent;
use foundation::timezones::{TimezoneCache, parse_timezone_pure, today_pure};
use futures::future::join_all;
use identity::rules::token_hash_pure;
use lists::model::ListEvent;
use routines::model::RoutineEvent;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use todos::model::{TodoChange, TodoEvent};

use crate::clients::check::{Batch, check_pure};
use crate::clients::execute::execute;
use crate::clients::generate::{Foreign, MISSING_ID, Scene, ZONES, random_operation};
use crate::cluster::chaos::maybe_strike;
use crate::cluster::{COPIES, Cluster};
use crate::engine::database::CONFLICT;
use crate::engine::random::Random;
use crate::engine::world::Group;
use crate::models::account::{AccountOperation, Secret};
use crate::models::kit::{Id, Window};
use crate::models::todos::Change;
use crate::models::user::{Moment, Notice, Operation, UserState};
use crate::models::{
    account, lists as list_models, routines as routine_models, todos as todo_models,
};

const ABANDONED_WORK_LIMIT: TimeDelta = TimeDelta::seconds(30);
const RESET_WAIT_POLLS_MAX: u32 = 5000;

pub struct Client {
    pub cluster: Arc<Cluster>,
    pub random: Random,
    pub email: String,
    pub foreign: Foreign,
    pub state: UserState,
    pub user_id: Option<i32>,
    zones: Vec<String>,
    floors: BTreeMap<Group, usize>,
}

pub fn snapshot(cluster: &Cluster, email: &str) -> (Option<i32>, UserState) {
    let identity = cluster.databases.identity.committed();
    let user_id = identity.user_by_email(email).and_then(|user| user.id);
    let mut state = UserState {
        account: account::state_pure(&identity, email),
        ..UserState::default()
    };
    if let Some(user_id) = user_id {
        state.todos = todo_models::state_pure(&cluster.databases.todos.committed(), user_id);
        state.lists = list_models::state_pure(&cluster.databases.lists.committed(), user_id);
        let routines = cluster.databases.routines.committed();
        state.routines = routine_models::state_pure(&routines, user_id);
    }
    (user_id, state)
}

fn notice_pure(kind: usize, event: &OutboxEvent) -> (Notice, i32, DateTime<Utc>) {
    let readable = "events are readable";
    match kind {
        0 => {
            let event: TodoEvent = serde_json::from_str(&event.payload).expect(readable);
            let change = match event.change {
                TodoChange::Todos(dates) => Change::Days(dates),
                TodoChange::Recurring => Change::Series,
            };
            let notice = Notice::Todos(event.version, change);
            (notice, event.user_id, event.at)
        }
        1 => {
            let event: ListEvent = serde_json::from_str(&event.payload).expect(readable);
            let id = event.list_id.map(Id::Known);
            let notice = Notice::List(event.version, id, event.action);
            (notice, event.user_id, event.at)
        }
        _ => {
            let event: RoutineEvent = serde_json::from_str(&event.payload).expect(readable);
            let id = event.routine_id.map(Id::Known);
            let notice = Notice::Routine(event.version, id, event.action);
            (notice, event.user_id, event.at)
        }
    }
}

fn operation_name_pure(operation: &Operation) -> String {
    let text = match operation {
        Operation::Import(_) => "Import".to_owned(),
        Operation::ReadTodos(..) => "ReadTodos".to_owned(),
        _ => format!("{operation:?}"),
    };
    let end = text
        .match_indices(['(', ',', ')'])
        .nth(1)
        .map_or(text.len(), |(end, _)| end);
    text[..end].to_owned()
}

fn choose_versions(random: &mut Random, state: &UserState, operations: &mut [Operation]) {
    let mut next = [
        state.todos.version + 1,
        state.lists.version + 1,
        state.routines.version + 1,
    ];
    let is_sequential = random.chance(60);
    for operation in operations {
        let (version, next) = match operation {
            Operation::Todos(_, version) => (version, &mut next[0]),
            Operation::Lists(_, version) => (version, &mut next[1]),
            Operation::Routines(_, version) => (version, &mut next[2]),
            _ => continue,
        };
        *version = match random.below(100) {
            0..=3 => *next - 1,
            4..=6 => i32::try_from(random.between(-1, i64::from(*next))).expect("it is small"),
            7..=9 => *next + 1,
            10 => *random.pick(&[i32::MIN, i32::MAX, 0]),
            _ => *next,
        };
        *next += i32::from(is_sequential);
    }
}

fn next_midnight_pure(now: DateTime<Utc>, zone: Tz) -> DateTime<Utc> {
    let tomorrow = today_pure(now, zone) + Days::new(1);
    let local = zone
        .from_local_datetime(&tomorrow.and_time(NaiveTime::MIN))
        .earliest();
    local
        .map_or(now + TimeDelta::hours(24), |local| {
            local.with_timezone(&Utc)
        })
        .max(now)
}

impl Client {
    pub fn new(cluster: &Arc<Cluster>, random: Random, email: String, foreign: Foreign) -> Self {
        Self {
            cluster: Arc::clone(cluster),
            random,
            email,
            foreign,
            state: UserState::default(),
            user_id: None,
            zones: Vec::new(),
            floors: BTreeMap::new(),
        }
    }

    fn zone_pure(&self) -> Tz {
        let zone = self.zones.last().map_or("UTC", String::as_str);
        parse_timezone_pure(zone).expect("stored zones are valid")
    }

    fn counts_pure(&self) -> [usize; 3] {
        let databases = &self.cluster.databases;
        [
            databases.todos.history_count(),
            databases.lists.history_count(),
            databases.routines.history_count(),
        ]
    }

    fn notices(&self, counts: [usize; 3], start: DateTime<Utc>) -> Vec<Notice> {
        let databases = &self.cluster.databases;
        let histories = [
            databases.todos.history_from(counts[0]),
            databases.lists.history_from(counts[1]),
            databases.routines.history_from(counts[2]),
        ];
        let now = self.cluster.world.state().now;
        let mut notices = Vec::new();
        for (kind, history) in histories.iter().enumerate() {
            for event in history
                .iter()
                .filter(|event| Some(event.user_id) == self.user_id)
            {
                let (notice, user_id, at) = notice_pure(kind, event);
                assert!(user_id == event.user_id);
                assert!((start..=now).contains(&at));
                notices.push(notice);
            }
        }
        notices
    }

    fn cached_zones(&self, user_id: i32) -> Vec<(Group, Tz)> {
        let instances = &self.cluster.instances;
        let copies = 0..usize::try_from(COPIES).expect("copies are few");
        let cached = copies.flat_map(|copy| {
            let todos = instances
                .todos
                .get(copy)
                .map(|item| Arc::clone(&item.cache));
            let routines = instances.routines.get(copy);
            let routines = routines.map(|item| Arc::clone(&item.cache));
            [
                instances.todos.group(copy).zip(todos),
                instances.routines.group(copy).zip(routines),
            ]
        });
        let zone = |(group, cache): (Group, Arc<TimezoneCache>)| Some((group, cache.get(user_id)?));
        cached.flatten().filter_map(zone).collect()
    }

    fn possible_zones(&mut self) -> Vec<Tz> {
        let Some(user_id) = self.user_id else {
            return vec![self.zone_pure()];
        };
        let mut oldest = self.zones.len() - 1;
        for (group, zone) in self.cached_zones(user_id) {
            let floor = self.floors.get(&group).copied().unwrap_or(0);
            let later = self.zones[floor..]
                .iter()
                .position(|name| name == zone.name());
            let position = floor + later.expect("a cached zone went back to an older one");
            self.floors.insert(group, position);
            oldest = oldest.min(position);
        }
        let zones = self.zones[oldest..].iter();
        zones
            .map(|name| parse_timezone_pure(name).expect("stored zones are valid"))
            .collect()
    }

    fn moments(&self, zones: &[Tz], window: &Window) -> Vec<Moment> {
        let instants = [window.start, window.end];
        let days: BTreeSet<NaiveDate> = zones
            .iter()
            .flat_map(|zone| instants.map(|instant| today_pure(instant, *zone)))
            .collect();
        let secrets = self.state.account.account.iter();
        let mut secrets = secrets
            .flat_map(|item| [&item.verification, &item.reset])
            .flatten();
        let is_expiring = secrets.any(|secret| match secret {
            Secret::Known(_, at) => (window.start..=window.end).contains(at),
            Secret::New => false,
        });
        let instants = if is_expiring {
            &instants[..]
        } else {
            &instants[..1]
        };
        let moments = days.iter().flat_map(|today| {
            instants.iter().map(|now| Moment {
                today: *today,
                now: *now,
            })
        });
        moments.collect()
    }

    fn remember_zones(&mut self, operations: &[Operation]) {
        for operation in operations {
            if let Operation::Account(
                AccountOperation::Register(_, _, Some(zone)) | AccountOperation::SetTimezone(zone),
            ) = operation
                && parse_timezone_pure(zone).is_some()
            {
                self.zones.push(zone.clone());
            }
        }
    }

    fn check_mail(&self) {
        let Some(account) = &self.state.account.account else {
            return;
        };
        let Some(Secret::Known(hash, _)) = account.verification else {
            return;
        };
        let mails = self.cluster.mailer.mails_to(&self.email);
        let is_sent = mails
            .iter()
            .any(|mail| !mail.is_reset && token_hash_pure(&mail.token) == hash);
        assert!(is_sent, "an account exists without its verification email");
    }

    fn adopt_snapshot(&mut self) {
        let (user_id, state) = snapshot(&self.cluster, &self.email);
        if self.user_id.is_none()
            && let Some(user_id) = user_id
        {
            self.cluster.watch(user_id);
        }
        self.user_id = user_id;
        self.state = state;
        if let Some(account) = &self.state.account.account {
            self.zones.push(account.timezone.clone());
        }
        self.check_mail();
    }

    pub async fn perform(&mut self, operations: Vec<Operation>) {
        let world = Arc::clone(&self.cluster.world);
        let start = world.state().now;
        let id_first_new = world.state().id_next;
        let counts = self.counts_pure();
        let conflicts = world.counted(CONFLICT);
        world.record(|| format!("{} batch {operations:?}", self.email));
        let user_id = self.user_id.unwrap_or(MISSING_ID);
        let before = self.possible_zones();
        self.remember_zones(&operations);
        self.remember_zones(&operations);
        let calls = operations
            .iter()
            .map(|item| execute(&self.cluster, user_id, item.clone()));
        let outcomes = join_all(calls).await;
        world.record(|| format!("{} outcomes {outcomes:?}", self.email));
        for (operation, outcome) in operations.iter().zip(&outcomes) {
            let result = if outcome.is_ok() {
                "accepted"
            } else {
                "refused"
            };
            world.count(&format!("{} {result}", operation_name_pure(operation)));
            if let Err(foundation::fault::Fault::Rejected(message)) = outcome {
                world.count(&format!("message: {message}"));
            }
        }
        let window = Window {
            start,
            end: world.state().now,
            id_first_new,
        };
        let is_left_running = operations
            .iter()
            .zip(&outcomes)
            .any(|(operation, outcome)| {
                matches!(operation, Operation::Import(_)) && outcome.is_err()
            });
        if is_left_running {
            world.sleep_for(ABANDONED_WORK_LIMIT).await;
        }
        let previous = self.state.clone();
        let mut zones = before;
        zones.extend(self.possible_zones());
        let moments = self.moments(&zones, &window);
        self.adopt_snapshot();
        let batch = Batch {
            before: previous,
            after: self.state.clone(),
            operations: operations.into_iter().zip(outcomes).collect(),
            notices: self.notices(counts, start),
            moments,
            window,
            is_database_failing: world.counted(CONFLICT) > conflicts,
        };
        if let Err(reason) = check_pure(&batch) {
            panic!("{} differs from the reference model\n{reason}", self.email);
        }
    }

    async fn request_reset(&mut self) {
        let world = Arc::clone(&self.cluster.world);
        let email = self.email.clone();
        let work = |service: Arc<identity::service::IdentityService>| async move {
            service.request_reset(&email).await
        };
        let outcome = self.cluster.instances.identity.call(&world, work).await;
        world.record(|| format!("{} asked for a reset: {outcome:?}", self.email));
        for _ in 0..RESET_WAIT_POLLS_MAX {
            let database = &self.cluster.databases.identity;
            if !database.committed().requests.contains_key(&self.email) {
                break;
            }
            world.sleep_for(TimeDelta::seconds(1)).await;
        }
        let (_, state) = snapshot(&self.cluster, &self.email);
        let mut expected = self.state.clone();
        let reset = state
            .account
            .account
            .as_ref()
            .and_then(|account| account.reset.clone());
        if let Some(account) = &mut expected.account.account {
            account.reset = reset;
        }
        assert!(
            expected == state,
            "a reset request changed more than the token"
        );
        self.state = state;
    }

    async fn wait(&mut self) {
        let world = Arc::clone(&self.cluster.world);
        let now = world.state().now;
        let delay = match self.random.below(100) {
            0..=54 => TimeDelta::microseconds(self.random.between(0, 2_000_000)),
            55..=74 => TimeDelta::seconds(self.random.between(0, 7200)),
            75..=91 => {
                let until = next_midnight_pure(now, self.zone_pure()) - now;
                (until - TimeDelta::microseconds(self.random.between(0, 50_000)))
                    .max(TimeDelta::zero())
            }
            92..=98 => TimeDelta::hours(self.random.between(20, 72)),
            _ => TimeDelta::days(self.random.between(25, 35)),
        };
        world.sleep_for(delay).await;
    }

    pub fn check_unchanged(&self) {
        let (_, state) = snapshot(&self.cluster, &self.email);
        assert!(
            state == self.state,
            "{} changed without a request",
            self.email
        );
    }

    fn is_locked_out_pure(&self) -> bool {
        let now = self.cluster.world.state().now;
        self.state.account.account.as_ref().is_some_and(|account| {
            let secret = account.verification.as_ref();
            !account.is_verified
                && secret.is_some_and(|secret| matches!(secret, Secret::Known(_, at) if *at < now))
        })
    }

    fn start_over(&mut self) {
        self.email = format!("again-{}", self.email);
        self.user_id = None;
        self.state = UserState::default();
        self.zones.clear();
        self.floors.clear();
    }

    pub async fn live(&mut self, batches: u32) {
        for _ in 0..batches {
            self.wait().await;
            self.check_unchanged();
            maybe_strike(&self.cluster, &mut self.random);
            if self.is_locked_out_pure() && self.random.chance(30) {
                self.start_over();
            }
            if self.random.chance(3) {
                self.request_reset().await;
                continue;
            }
            let mails = self.cluster.mailer.mails_to(&self.email);
            let scene = Scene {
                state: &self.state,
                foreign: self.foreign,
                today: today_pure(self.cluster.world.state().now, self.zone_pure()),
                email: &self.email,
                mails: &mails,
            };
            let count = self.random.below(3) + 1;
            let random = &mut self.random;
            let mut operations: Vec<Operation> = (0..count)
                .map(|_| random_operation(random, &scene))
                .collect();
            if random.chance(15) {
                let copy = operations[0].clone();
                operations.push(copy);
                operations.truncate(3);
            }
            choose_versions(random, &self.state, &mut operations);
            self.perform(operations).await;
        }
        self.travel().await;
    }

    async fn travel(&mut self) {
        if self.user_id.is_none() {
            return;
        }
        let zones = [(); 3].map(|()| (*self.random.pick(&ZONES)).to_owned());
        let operations = zones.map(|zone| Operation::Account(AccountOperation::SetTimezone(zone)));
        self.perform(operations.to_vec()).await;
        self.cluster.world.sleep_for(TimeDelta::seconds(5)).await;
    }
}
