use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use foundation::outbox::OutboxEvent;
use foundation::timezones::parse_timezone_pure;
use identity::import::Format;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::clients::device::{Account, Device, is_near_midnight_pure};
use crate::clients::execute::execute;
use crate::clients::generate::{Foreign, MISSING_ID, number_pure};
use crate::clients::user::{Client, snapshot};
use crate::cluster::chaos::random_rates;
use crate::cluster::{COPIES, Cluster, Place};
use crate::engine::executor;
use crate::engine::random::Random;
use crate::engine::world::{CLIENTS, NO_FAULTS, World};
use crate::models::account::AccountOperation;
use crate::models::kit::Id;
use crate::models::lists::ListsOperation;
use crate::models::routines::RoutinesOperation;
use crate::models::todos::{Target, TodosOperation};
use crate::models::user::{Operation, Reply, UserState, changed_lines_pure};

const PASSWORD: &str = "Passw0rd!";
const DEVICE_ROUNDS: u32 = 3;
const SETTLE_POLLS_MAX: u32 = 10_000;

const START_DATES: [(i32, u32, u32); 12] = [
    (2024, 2, 27),
    (2025, 2, 27),
    (2028, 2, 28),
    (2025, 12, 30),
    (2025, 1, 30),
    (2025, 3, 8),
    (2025, 10, 25),
    (2025, 4, 5),
    (2025, 9, 6),
    (2026, 4, 29),
    (2026, 8, 31),
    (2027, 6, 15),
];

#[derive(Deserialize)]
struct EventVersion {
    version: i32,
}

pub struct Summary {
    pub trace: u64,
    pub steps: u64,
    pub counts: BTreeMap<String, u64>,
}

fn random_start(random: &mut Random) -> DateTime<Utc> {
    let (year, month, day) = *random.pick(&START_DATES);
    let date = NaiveDate::from_ymd_opt(year, month, day).expect("start dates are valid");
    let midnight = date
        .and_hms_opt(0, 0, 0)
        .expect("midnight is valid")
        .and_utc();
    midnight + TimeDelta::seconds(random.between(0, 86_399))
}

async fn must(cluster: &Arc<Cluster>, user_id: i32, operation: Operation) -> Reply {
    let outcome = execute(cluster, user_id, operation).await;
    outcome.unwrap_or_else(|fault| panic!("a calm operation failed: {fault:?}"))
}

async fn register(cluster: &Arc<Cluster>, email: &str) -> i32 {
    let zone = Some("UTC".to_owned());
    let operation = AccountOperation::Register(email.to_owned(), PASSWORD.to_owned(), zone);
    must(cluster, MISSING_ID, Operation::Account(operation)).await;
    snapshot(cluster, email).0.expect("the account exists")
}

fn first_foreign_pure(state: &UserState) -> Foreign {
    let sheet = &state.lists.sheets[0];
    let plan = &state.routines.plans[0];
    let day = state
        .todos
        .days
        .values()
        .next()
        .expect("a todo was created");
    Foreign {
        todo: number_pure(day[0].id),
        series: number_pure(state.todos.series[0].id),
        list: number_pure(sheet.id),
        item: number_pure(sheet.lines[0].id),
        routine: number_pure(plan.id),
        step: number_pure(plan.stages[0].id),
        run: number_pure(plan.runs[0].id),
    }
}

async fn change_todos(cluster: &Arc<Cluster>, user_id: i32, operation: TodosOperation) {
    let versions = &cluster.databases.todos.committed().versions;
    let version = versions.get(&user_id).copied().unwrap_or(0) + 1;
    must(cluster, user_id, Operation::Todos(operation, version)).await;
}

async fn change_lists(cluster: &Arc<Cluster>, user_id: i32, operation: ListsOperation) {
    let versions = &cluster.databases.lists.committed().versions;
    let version = versions.get(&user_id).copied().unwrap_or(0) + 1;
    must(cluster, user_id, Operation::Lists(operation, version)).await;
}

async fn change_routines(cluster: &Arc<Cluster>, user_id: i32, operation: RoutinesOperation) {
    let versions = &cluster.databases.routines.committed().versions;
    let version = versions.get(&user_id).copied().unwrap_or(0) + 1;
    must(cluster, user_id, Operation::Routines(operation, version)).await;
}

async fn furnish(cluster: &Arc<Cluster>, user_id: i32) {
    let today = cluster.world.state().now.date_naive();
    let create = TodosOperation::Create("water plants every day".to_owned(), today, None);
    change_todos(cluster, user_id, create).await;
    let name = "Private".to_owned();
    change_lists(cluster, user_id, ListsOperation::CreateList(name.clone())).await;
    change_routines(cluster, user_id, RoutinesOperation::Create(name.clone())).await;
    let lists = cluster.databases.lists.committed();
    let list = lists.lists.values().find(|list| list.user_id == user_id);
    let list = Target {
        id: list.expect("it exists").id,
        is_foreign: false,
    };
    let create = ListsOperation::CreateItem(list, name.clone(), None);
    change_lists(cluster, user_id, create).await;
    let routines = cluster.databases.routines.committed();
    let routine = routines
        .routines
        .values()
        .find(|routine| routine.user_id == user_id);
    let routine = Target {
        id: routine.expect("it exists").id,
        is_foreign: false,
    };
    let create = RoutinesOperation::AddStep(routine, name, None, None);
    change_routines(cluster, user_id, create).await;
    change_routines(cluster, user_id, RoutinesOperation::Start(routine)).await;
}

async fn settle(cluster: &Arc<Cluster>) {
    let world = &cluster.world;
    world.state().rates = NO_FAULTS;
    world.sleep_for(TimeDelta::minutes(1)).await;
    world.state().partitions.clear();
    cluster.broker.wake_consumers();
    cluster.start_all();
    drain(cluster).await;
    check_caches(cluster, true);
    world.sleep_for(TimeDelta::minutes(181)).await;
    drain(cluster).await;
}

async fn drain(cluster: &Arc<Cluster>) {
    let world = &cluster.world;
    let databases = &cluster.databases;
    for _ in 0..SETTLE_POLLS_MAX {
        let left = databases.identity.outbox_count()
            + databases.todos.outbox_count()
            + databases.lists.outbox_count()
            + databases.routines.outbox_count();
        if left == 0 {
            world.sleep_for(TimeDelta::seconds(5)).await;
            return;
        }
        world.sleep_for(TimeDelta::seconds(1)).await;
    }
    panic!("the outboxes did not empty after the faults stopped");
}

fn check_published(cluster: &Cluster) {
    let databases = &cluster.databases;
    let histories = [
        ("identity", databases.identity.history_from(0)),
        ("todos", databases.todos.history_from(0)),
        ("lists", databases.lists.history_from(0)),
        ("routines", databases.routines.history_from(0)),
    ];
    for (name, history) in histories {
        let committed: BTreeSet<i64> = history.iter().map(|event| event.id).collect();
        assert!(
            cluster.broker.event_ids(name) == committed,
            "{name} lost or invented events"
        );
    }
}

fn check_history(history: &[OutboxEvent], versions: &BTreeMap<i32, i32>) {
    let mut raised = BTreeMap::<i32, i32>::new();
    for event in history {
        let payload: EventVersion = serde_json::from_str(&event.payload).expect("it is readable");
        let last = raised.entry(event.user_id).or_insert(0);
        assert!(
            payload.version == *last + 1,
            "a version was skipped or reused"
        );
        *last = payload.version;
    }
    assert!(raised == *versions, "a stored version has no event");
}

fn check_versions(cluster: &Cluster) {
    let databases = &cluster.databases;
    let todos = databases.todos.history_from(0);
    check_history(&todos, &databases.todos.committed().versions);
    let lists = databases.lists.history_from(0);
    check_history(&lists, &databases.lists.committed().versions);
    let routines = databases.routines.history_from(0);
    check_history(&routines, &databases.routines.committed().versions);
}

fn check_caches(cluster: &Cluster, may_be_cold: bool) {
    let identity = cluster.databases.identity.committed();
    for (user_id, user) in &identity.users {
        let zone = parse_timezone_pure(&user.timezone);
        assert!(zone.is_some());
        for copy in 0..usize::try_from(COPIES).expect("copies are few") {
            let todos = cluster.instances.todos.get(copy).expect("everything runs");
            let routines = cluster
                .instances
                .routines
                .get(copy)
                .expect("everything runs");
            for cached in [todos.cache.get(*user_id), routines.cache.get(*user_id)] {
                let is_cold = may_be_cold && cached.is_none();
                assert!(is_cold || cached == zone, "a timezone cache is stale");
            }
        }
    }
}

async fn check_delivery(cluster: &Arc<Cluster>, user_ids: &[i32]) {
    cluster
        .received
        .lock()
        .expect("a panic ends the process")
        .clear();
    let today = cluster.world.state().now.date_naive();
    for user_id in user_ids {
        let text = "last one".to_owned();
        let create = TodosOperation::Create(text.clone(), today, None);
        change_todos(cluster, *user_id, create).await;
        change_lists(cluster, *user_id, ListsOperation::CreateList(text.clone())).await;
        change_routines(cluster, *user_id, RoutinesOperation::Create(text)).await;
    }
    cluster.world.sleep_for(TimeDelta::seconds(5)).await;
    let received = cluster
        .received
        .lock()
        .expect("a panic ends the process")
        .clone();
    for user_id in user_ids {
        for place in [Place::Todos, Place::Lists, Place::Routines] {
            for copy in 0..usize::try_from(COPIES).expect("copies are few") {
                let is_received = received.iter().any(|(at, instance, user, _)| {
                    *at == place && *instance == copy && user == user_id
                });
                assert!(
                    is_received,
                    "{place:?} {copy} delivered nothing to {user_id}"
                );
            }
        }
    }
}

fn portable_pure(state: &UserState) -> UserState {
    let mut state = state.clone();
    state.account = Default::default();
    state.todos.rolled = None;
    state.todos.version = 0;
    state.lists.version = 0;
    state.routines.version = 0;
    for series in &mut state.todos.series {
        series.id = Id::New;
    }
    for entry in state.todos.days.values_mut().flatten() {
        entry.id = Id::New;
    }
    state.lists.sheets.iter_mut().for_each(|sheet| {
        sheet.id = Id::New;
        sheet.lines.iter_mut().for_each(|line| line.id = Id::New);
    });
    state.routines.plans.iter_mut().for_each(|plan| {
        plan.id = Id::New;
        plan.runs.clear();
        plan.dismissed.clear();
        plan.stages.iter_mut().for_each(|stage| stage.id = Id::New);
    });
    state
        .lists
        .sheets
        .sort_by(|one, other| one.name.cmp(&other.name));
    state
        .routines
        .plans
        .sort_by(|one, other| one.name.cmp(&other.name));
    state
}

async fn check_round_trip(cluster: &Arc<Cluster>, email: &str, user_id: i32) {
    let world = &cluster.world;
    let identity = &cluster.instances.identity;
    let export = |service: Arc<identity::service::IdentityService>| async move {
        service.export(user_id).await
    };
    let file = identity
        .call(world, export)
        .await
        .expect("a calm export succeeds");
    let data = serde_json::to_value(&file).expect("exports serialize");
    let copy = format!("copy-of-{email}");
    let copy_id = register(cluster, &copy).await;
    let import = |service: Arc<identity::service::IdentityService>| async move {
        service.import(copy_id, Format::Todue, data).await
    };
    let outcome = identity
        .call(world, import)
        .await
        .expect("a calm import succeeds");
    assert!(outcome.is_success);
    let stats = outcome.stats.expect("successful imports have counts");
    assert!(stats.warnings.is_empty(), "{:?}", stats.warnings);
    assert!(usize::try_from(stats.todos) == Ok(file.todos.len()));
    assert!(usize::try_from(stats.recurring) == Ok(file.recurring_todos.len()));
    let imported = snapshot(cluster, &copy).1;
    let has_todos = !file.todos.is_empty() || !file.recurring_todos.is_empty();
    assert!(imported.todos.version == i32::from(has_todos));
    assert!(imported.lists.version == i32::from(!imported.lists.sheets.is_empty()));
    assert!(imported.routines.version == i32::from(!imported.routines.plans.is_empty()));
    let original = portable_pure(&snapshot(cluster, email).1);
    let imported = portable_pure(&imported);
    if original != imported {
        let changed = changed_lines_pure(&format!("{original:#?}"), &format!("{imported:#?}"));
        panic!("an exported file imports differently\n{changed}");
    }
}

async fn check_devices(cluster: &Arc<Cluster>, devices: &mut [Device], account: &Account) {
    while is_near_midnight_pure(cluster.world.state().now) {
        cluster.world.sleep_for(TimeDelta::minutes(5)).await;
    }
    for _ in 0..DEVICE_ROUNDS {
        for device in &mut *devices {
            device.catch_up().await;
        }
        cluster.world.sleep_for(TimeDelta::seconds(5)).await;
    }
    for device in devices {
        device.check_current().await;
    }
    account.check_refused(cluster);
}

async fn story(cluster: Arc<Cluster>, mut random: Random) {
    cluster.start_all();
    let bystander = "bystander@example.com";
    let bystander_id = register(&cluster, bystander).await;
    cluster.watch(bystander_id);
    furnish(&cluster, bystander_id).await;
    let (_, untouched) = snapshot(&cluster, bystander);
    let foreign = first_foreign_pure(&untouched);
    let shared_id = register(&cluster, "shared@example.com").await;
    let account = Account::default();
    let device_count = u32::try_from(random.between(2, 3)).expect("devices are few");
    let numbers = (0..device_count).flat_map(|number| {
        [Place::Todos, Place::Lists, Place::Routines].map(|place| (place, number))
    });
    let steps = u32::try_from(random.between(10, 40)).expect("steps are few");
    let devices: Vec<_> = numbers
        .map(|key| {
            let mut device = Device::new(&cluster, &account, random.fork(), shared_id, key);
            async move {
                device.live(steps).await;
                device
            }
        })
        .collect();
    cluster.world.state().rates = random_rates(&mut random);
    let users = random.below(3) + 1;
    let batches = u32::try_from(random.between(20, 80)).expect("batches are few");
    let clients = (0..users).map(|number| {
        let email = format!("user{number}@example.com");
        let mut client = Client::new(&cluster, random.fork(), email, foreign);
        async move {
            client.live(batches).await;
            client
        }
    });
    let clients = futures::future::join_all(clients.collect::<Vec<_>>());
    let devices = futures::future::join_all(devices);
    let (clients, mut devices) = futures::future::join(clients, devices).await;
    settle(&cluster).await;
    check_published(&cluster);
    check_caches(&cluster, false);
    clients.iter().for_each(Client::check_unchanged);
    check_devices(&cluster, &mut devices, &account).await;
    assert!(
        snapshot(&cluster, bystander).1 == untouched,
        "the bystander's data changed"
    );
    for client in &clients {
        if let Some(user_id) = client.user_id {
            check_round_trip(&cluster, &client.email, user_id).await;
        }
    }
    let mut user_ids: Vec<i32> = clients.iter().filter_map(|client| client.user_id).collect();
    user_ids.push(bystander_id);
    check_delivery(&cluster, &user_ids).await;
    check_versions(&cluster);
    cluster.crash_all();
    cluster.world.finish();
}

pub fn run_seed(seed: u64, is_verbose: bool) -> Summary {
    let mut random = Random::new(seed);
    let world = World::new(random.next(), random_start(&mut random), is_verbose);
    let cluster = Cluster::new(&world);
    world.spawn(CLIENTS, story(Arc::clone(&cluster), random));
    let steps = executor::run(&world);
    let counts = std::mem::take(&mut world.state().counts);
    Summary {
        trace: world.trace(),
        steps,
        counts,
    }
}
