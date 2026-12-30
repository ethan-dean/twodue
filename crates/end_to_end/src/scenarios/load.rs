use foundation::timezones::today_pure;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use crate::api::{Api, PASSWORD, Session, now, pause};

const LOAD_USERS: u32 = 40;
const LOAD_ROUNDS: u32 = 15;
const TIMING_SAMPLES: u32 = 15;
const QUIET_DELAY: Duration = Duration::from_millis(300);
const TIMING_RATIO_MAX: f64 = 1.5;
const STALL_MAX: Duration = Duration::from_millis(500);
const IMPORT_TIME_MAX: Duration = Duration::from_secs(60);
const IMPORT_MEMORY_MAX: u64 = 700;
const RECORDS: u32 = 100_000;
const RECORDS_PER_DAY: u32 = 250;
pub const PROCESSES: [&str; 8] = [
    "router",
    "router_open",
    "identity",
    "todos",
    "lists",
    "routines",
    "postgres",
    "nats",
];

fn kilobytes_pure(text: &str, key: &str) -> u64 {
    let line = text.lines().find_map(|line| line.strip_prefix(key));
    let number = line.and_then(|line| line.split_whitespace().next());
    number.and_then(|number| number.parse().ok()).unwrap_or(0)
}

fn group_of(process: &Path) -> Option<u32> {
    let stat = std::fs::read_to_string(process.join("stat")).ok()?;
    let (_, rest) = stat.rsplit_once(") ")?;
    rest.split(' ').nth(2)?.parse().ok()
}

fn resident_megabytes(group: u32) -> u64 {
    let output = Command::new("ps")
        .args(["-ax", "-o", "pgid=,rss="])
        .output();
    let listing = output.expect("processes are listed").stdout;
    let listing = String::from_utf8_lossy(&listing);
    let sizes = listing.lines().filter_map(|line| {
        let (owner, size) = line.trim().split_once(' ')?;
        (owner.parse() == Ok(group)).then(|| size.trim().parse::<u64>().ok())?
    });
    sizes.sum::<u64>() / 1024
}

fn megabytes(api: &Api, name: &str) -> u64 {
    let group = api.environment.pid(name).expect("the process runs");
    if !cfg!(target_os = "linux") {
        return resident_megabytes(group);
    }
    let processes = std::fs::read_dir("/proc").expect("processes are listed");
    let paths = processes.filter_map(|entry| Some(entry.ok()?.path()));
    let members = paths.filter(|path| group_of(path) == Some(group));
    let sizes = members.map(|path| {
        let usage = std::fs::read_to_string(path.join("smaps_rollup"));
        kilobytes_pure(&usage.unwrap_or_default(), "Pss:")
    });
    sizes.sum::<u64>() / 1024
}

fn peak_megabytes(api: &Api, name: &str) -> u64 {
    let pid = api.environment.pid(name).expect("the process runs");
    if !cfg!(target_os = "linux") {
        return resident_megabytes(pid);
    }
    let status = std::fs::read_to_string(format!("/proc/{pid}/status"));
    kilobytes_pure(&status.expect("the process runs"), "VmHWM:") / 1024
}

pub fn report_memory(api: &Api, label: &str) {
    let sizes = PROCESSES.map(|name| (name, megabytes(api, name)));
    let total: u64 = sizes.iter().map(|(_, size)| size).sum();
    let parts = sizes.map(|(name, size)| format!("{name} {size}"));
    println!("memory {label}: {total} MB ({})", parts.join(", "));
}

fn elapsed_since(started: chrono::DateTime<chrono::Utc>) -> Duration {
    (now() - started).to_std().unwrap_or_default()
}

async fn wrong_login(api: &Api, email: &str) -> Duration {
    let arguments = json!({ "email": email, "password": "Wrong_passw0rd" });
    let started = now();
    let problem = api.call(None, "login", arguments).await;
    let problem = problem.expect_err("the password is wrong");
    assert!(problem.message == "Invalid email or password");
    elapsed_since(started)
}

async fn reset_request(api: &Api, email: &str) -> Duration {
    let started = now();
    let reply = api
        .call(None, "requestPasswordReset", json!({ "email": email }))
        .await;
    assert!(reply.is_ok());
    elapsed_since(started)
}

fn median_pure(mut samples: Vec<Duration>) -> f64 {
    samples.sort();
    samples[samples.len() / 2].as_secs_f64()
}

fn check_similar(label: &str, known: Vec<Duration>, unknown: Vec<Duration>) {
    let (known, unknown) = (median_pure(known), median_pure(unknown));
    println!("{label}: known {known:.4} s, unknown {unknown:.4} s");
    let difference = (known - unknown).abs();
    let is_close = known.max(unknown) / known.min(unknown) < TIMING_RATIO_MAX;
    assert!(is_close || difference < 0.003);
}

pub async fn account_timing(api: Arc<Api>) {
    let session = api.user("timing").await;
    let (mut known, mut unknown) = (Vec::new(), Vec::new());
    let (mut known_reset, mut unknown_reset) = (Vec::new(), Vec::new());
    for index in 0..TIMING_SAMPLES {
        let stranger = format!("stranger{index}@example.com");
        known.push(wrong_login(&api, &session.email).await);
        unknown.push(wrong_login(&api, &stranger).await);
        pause(QUIET_DELAY).await;
        unknown_reset.push(reset_request(&api, &stranger).await);
        pause(QUIET_DELAY).await;
        known_reset.push(reset_request(&api, &session.email).await);
    }
    check_similar("login", known, unknown);
    check_similar("reset request", known_reset, unknown_reset);
}

pub async fn hashing_load(api: Arc<Api>) {
    let session = api.user("hashing").await;
    let login = json!({ "email": session.email, "password": PASSWORD });
    let logins = futures::future::join_all((0..40).map(|_| api.call(None, "login", login.clone())));
    let probe = async {
        let mut slowest = Duration::ZERO;
        for _ in 0..50 {
            let started = now();
            session.ok("me", json!({})).await;
            slowest = slowest.max(elapsed_since(started));
        }
        slowest
    };
    let (logins, slowest) = tokio::join!(logins, probe);
    assert!(logins.iter().all(Result::is_ok));
    println!("slowest other request during 40 logins: {slowest:?}");
    assert!(slowest < STALL_MAX);
}

async fn busy_user(session: Session) -> u32 {
    let mut calls = 0;
    let list = session
        .ok("createLaterList", json!({ "listName": "busy" }))
        .await;
    let routine = session.ok("createRoutine", json!({ "name": "busy" })).await;
    for round in 0..LOAD_ROUNDS {
        let todo = session.add_todo(&format!("todo {round}"), 0).await;
        session
            .ok("completeTodo", json!({ "id": todo["id"] }))
            .await;
        session.todos(0).await;
        let item = json!({ "listId": list["id"], "text": "item" });
        session.ok("createLaterListTodo", item).await;
        session
            .ok("laterListTodos", json!({ "listId": list["id"] }))
            .await;
        let run = json!({ "routineId": routine["id"] });
        let run = session.ok("startRoutine", run).await;
        session
            .ok(
                "finishRoutineExecution",
                json!({ "completionId": run["id"] }),
            )
            .await;
        calls += 7;
    }
    calls
}

pub async fn many_users(api: Arc<Api>) {
    let users = (0..LOAD_USERS).map(|_| api.user("busy"));
    let users = futures::future::join_all(users).await;
    let mut listeners = Vec::new();
    for user in &users {
        listeners.push(api.subscribe(Some(&user.token), "todoEvents").await);
    }
    let started = now();
    let calls = futures::future::join_all(users.into_iter().map(busy_user)).await;
    let calls: u32 = calls.into_iter().sum();
    let elapsed = elapsed_since(started);
    let rate = f64::from(calls) / elapsed.as_secs_f64();
    println!("{LOAD_USERS} users made {calls} calls in {elapsed:?}, {rate:.0} per second");
    report_memory(&api, "under load");
}

fn large_file_pure(first_day: chrono::NaiveDate) -> Value {
    let todos: Vec<Value> = (0..RECORDS)
        .map(|index| {
            let days = chrono::Days::new(u64::from(index / RECORDS_PER_DAY));
            let date = (first_day + days).to_string();
            json!({ "text": "t", "assignedDate": date, "instanceDate": date, "position": index })
        })
        .collect();
    json!({ "todos": todos })
}

pub async fn large_import(api: Arc<Api>) {
    let session = api.user("large").await;
    let first_day = today_pure(now(), chrono_tz::UTC) + chrono::Days::new(1);
    let arguments = json!({ "format": "TODUE", "data": large_file_pure(first_day) });
    let started = now();
    let reply = session.ok("importData", arguments).await;
    let elapsed = elapsed_since(started);
    assert!(reply["success"] == true, "{reply}");
    assert!(reply["stats"]["todosImported"] == RECORDS);
    assert!(elapsed < IMPORT_TIME_MAX, "the import took {elapsed:?}");
    let peaks = ["router_open", "identity", "todos"].map(|name| (name, peak_megabytes(&api, name)));
    println!("import of {RECORDS} records: {elapsed:?}, peak MB {peaks:?}");
    assert!(peaks.iter().all(|(_, peak)| *peak < IMPORT_MEMORY_MAX));
    let export = session.ok("exportData", json!({})).await;
    let todos = export["todos"].as_array().expect("a list");
    assert!(todos.len() == usize::try_from(RECORDS).expect("a small number"));
    report_memory(&api, "after the large import");
}
