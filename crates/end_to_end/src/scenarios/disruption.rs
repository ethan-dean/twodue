#![allow(clippy::disallowed_methods)]

use foundation::fault::{CONFLICT_MESSAGE, INTERNAL_MESSAGE};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use workbench::environment::SERVICES;

use crate::api::{Api, PASSWORD, Session, now, pause, token_pure};
use crate::scenarios::limits::service_port_pure;

const RECOVERY_ATTEMPTS_MAX: u32 = 150;
const RECOVERY_DELAY: Duration = Duration::from_millis(200);
const SHUTDOWN_MAX: Duration = Duration::from_secs(25);

async fn recovers(session: &Session, operation: &str, arguments: Value) -> Value {
    let mut last = None;
    for _ in 0..RECOVERY_ATTEMPTS_MAX {
        match session.call(operation, arguments.clone()).await {
            Ok(reply) => return reply,
            Err(problem) => last = Some(problem),
        }
        pause(RECOVERY_DELAY).await;
    }
    panic!("{operation} never recovered: {last:?}");
}

async fn everything_works(session: &Session) {
    recovers(session, "me", json!({})).await;
    recovers(session, "todos", json!({ "date": session.day_pure(0) })).await;
    recovers(session, "laterLists", json!({})).await;
    recovers(session, "routines", json!({})).await;
    for operation in ["todoEvents", "laterListEvents", "routineEvents"] {
        session.listen(operation).await;
    }
}

async fn user_writes(session: Session, stop: Arc<AtomicBool>) -> (u32, u32) {
    let (mut accepted, mut refused) = (0, 0);
    while !stop.load(Ordering::Relaxed) {
        let arguments = json!({ "text": "kept", "assignedDate": session.day_pure(9) });
        match session.call("createTodo", arguments).await {
            Ok(_) => accepted += 1,
            Err(_) => refused += 1,
        }
        pause(Duration::from_millis(20)).await;
    }
    (accepted, refused)
}

async fn while_writing<Work: Future<Output = ()>>(session: &Session, label: &str, work: Work) {
    let before = recovers(session, "todos", json!({ "date": session.day_pure(9) })).await;
    let stop = Arc::new(AtomicBool::new(false));
    let writes = tokio::spawn(user_writes(session.clone(), Arc::clone(&stop)));
    pause(Duration::from_millis(500)).await;
    work.await;
    pause(Duration::from_millis(500)).await;
    stop.store(true, Ordering::Relaxed);
    let (accepted, refused) = writes.await.expect("a panic ends the process");
    println!("{label}: {accepted} writes accepted, {refused} refused");
    let after = recovers(session, "todos", json!({ "date": session.day_pure(9) })).await;
    let count = |todos: &Value| todos.as_array().map_or(0, Vec::len);
    let added = u32::try_from(count(&after) - count(&before)).expect("a small number");
    assert!(accepted > 0);
    assert!(
        (accepted..=accepted + refused).contains(&added),
        "{added} todos were stored"
    );
}

pub async fn service_restarts(api: Arc<Api>) {
    let session = api.user("restarts").await;
    for service in SERVICES {
        for signal in ["-TERM", "-KILL"] {
            let label = format!("{service} restarted with {signal}");
            while_writing(&session, &label, async {
                api.environment.stop_one(service, signal);
                api.environment.start_service(service).expect("it starts");
                let ready = api.environment.wait_for_service(service).await;
                ready.expect("it becomes ready");
            })
            .await;
            everything_works(&session).await;
        }
    }
}

pub async fn broker_restarts(api: Arc<Api>) {
    let session = api.user_in("broker", "Pacific/Pago_Pago").await;
    session.add_todo("known", 0).await;
    let mut events = session.listen("todoEvents").await;
    api.environment.stop_one("nats", "-TERM");
    session.add_todo("made while the broker was down", 4).await;
    let moved = json!({ "timezone": "Pacific/Kiritimati" });
    session.ok("updateTimezone", moved).await;
    events.stays_quiet().await;
    api.environment
        .start_nats()
        .await
        .expect("the broker starts");
    events
        .expect(&[("TODOS_CHANGED", json!({ "dates": [session.day_pure(4)] }))])
        .await;
    let zone = chrono_tz::Pacific::Kiritimati;
    let today = now().with_timezone(&zone).date_naive().to_string();
    for _ in 0..RECOVERY_ATTEMPTS_MAX {
        session.ok("todos", json!({ "date": today })).await;
        if session.todos(0).await.is_empty() {
            while_writing(&session, "broker killed", async {
                api.environment.stop_one("nats", "-KILL");
                pause(Duration::from_secs(1)).await;
                api.environment
                    .start_nats()
                    .await
                    .expect("the broker starts");
            })
            .await;
            return everything_works(&session).await;
        }
        pause(RECOVERY_DELAY).await;
    }
    panic!("the timezone change was lost");
}

pub async fn broker_loses_everything(api: Arc<Api>) {
    let session = api.user("brokenbroker").await;
    let _events = session.listen("todoEvents").await;
    api.environment.stop_one("nats", "-KILL");
    std::fs::remove_dir_all(api.environment.directory.join("nats")).expect("it had files");
    api.environment
        .start_nats()
        .await
        .expect("the broker starts");
    everything_works(&session).await;
}

async fn is_healthy(api: &Api, service: &str, path: &str) -> bool {
    let port = service_port_pure(api, service);
    let url = format!("http://127.0.0.1:{port}/health/{path}");
    let reply = api.http.get(url).send().await;
    reply.is_ok_and(|reply| reply.status().is_success())
}

pub async fn database_restarts(api: Arc<Api>) {
    let session = api.user("database").await;
    session.todos(0).await;
    api.environment.stop_one("postgres", "-INT");
    for operation in ["me", "laterLists", "routines"] {
        let problem = session.call(operation, json!({})).await;
        let problem = problem.expect_err("the database is down");
        assert!(problem.code == "INTERNAL", "{operation}: {problem:?}");
        assert!(
            problem.message == INTERNAL_MESSAGE,
            "{operation}: {problem:?}"
        );
    }
    for service in SERVICES {
        assert!(is_healthy(&api, service, "live").await);
        assert!(!is_healthy(&api, service, "ready").await);
    }
    api.environment
        .start_postgres()
        .await
        .expect("the database starts");
    everything_works(&session).await;
    while_writing(&session, "database killed", async {
        api.environment.stop_one("postgres", "-QUIT");
        api.environment
            .start_postgres()
            .await
            .expect("the database starts");
    })
    .await;
    everything_works(&session).await;
}

pub async fn cold_timezones(api: Arc<Api>) {
    let session = api.user_in("cold", "Pacific/Kiritimati").await;
    let restart = async |service: &str| {
        api.environment.stop_one(service, "-TERM");
        api.environment.start_service(service).expect("it starts");
        let ready = api.environment.wait_for_service(service).await;
        ready.expect("it becomes ready");
    };
    let today = json!({ "date": session.day_pure(0) });
    restart("todos").await;
    recovers(&session, "todos", today.clone()).await;
    restart("todos").await;
    restart("routines").await;
    pause(Duration::from_secs(1)).await;
    restart("identity").await;
    pause(Duration::from_secs(3)).await;
    api.environment.stop_one("identity", "-TERM");
    recovers(&session, "todos", today.clone()).await;
    recovers(&session, "pendingRoutinePrompts", json!({})).await;
    restart("todos").await;
    pause(Duration::from_secs(1)).await;
    let problem = session.call("todos", today.clone()).await;
    let problem = problem.expect_err("the timezone is unknown");
    assert!(problem.code == "INTERNAL", "{problem:?}");
    api.environment
        .start_service("identity")
        .expect("it starts");
    recovers(&session, "todos", today).await;
    everything_works(&session).await;
}

pub async fn failed_import(api: Arc<Api>) {
    let session = api.user("halfimport").await;
    api.environment.stop_one("lists", "-TERM");
    let date = session.day_pure(3);
    let data = json!({
        "todos": [{ "text": "saved", "assignedDate": date, "instanceDate": date }],
        "laterLists": [{ "listName": "lost", "todos": [] }],
        "routines": [{ "name": "never tried" }],
    });
    let arguments = json!({ "format": "TODUE", "data": data });
    let reply = session.ok("importData", arguments).await;
    assert!(reply["success"] == false, "{reply}");
    let message = reply["message"].as_str().expect("a message");
    let start = "Import failed while saving later lists, which may or may not have been saved. \
         Already imported: todos.";
    assert!(message.starts_with(start), "{message}");
    assert!(reply["stats"]["todosImported"] == 1);
    assert!(reply["stats"]["laterListsImported"] == 0);
    api.environment.start_service("lists").expect("it starts");
    let ready = api.environment.wait_for_service("lists").await;
    ready.expect("it becomes ready");
    everything_works(&session).await;
    assert!(session.todos(3).await.len() == 1);
    assert!(session.ok("laterLists", json!({})).await == json!([]));
    assert!(session.ok("routines", json!({})).await == json!([]));
}

pub async fn mail_outage(api: Arc<Api>) {
    let session = api.user("mail").await;
    api.environment.stop_one("mailbox", "-TERM");
    let email = api.new_email("unmailed");
    let arguments = json!({ "email": email, "password": PASSWORD });
    let problem = api.call(None, "register", arguments).await;
    let problem = problem.expect_err("no email can be sent");
    let message = "Failed to send email: the email service is unavailable";
    assert!(problem.message == message, "{problem:?}");
    let reset = json!({ "email": session.email });
    let reply = api.call(None, "requestPasswordReset", reset.clone()).await;
    assert!(reply.is_ok(), "{reply:?}");
    api.environment
        .start_mailbox()
        .await
        .expect("the mailbox starts");
    api.register(&email, "UTC").await;
    api.call(None, "requestPasswordReset", reset)
        .await
        .expect("it is accepted");
    let mails = api.wait_for_emails(&session.email, 1).await;
    let reset = json!({ "token": token_pure(&mails[0]), "newPassword": PASSWORD });
    api.call(None, "resetPassword", reset)
        .await
        .expect("the link works");
}

pub async fn login_without_todos(api: Arc<Api>) {
    let session = api.user("partial").await;
    api.environment.stop_one("todos", "-TERM");
    let query = "mutation ($email: String!, $password: String!) \
         { login(email: $email, password: $password) { token user { id lastRolloverDate } } }";
    let variables = json!({ "email": session.email, "password": PASSWORD });
    let body = json!({ "query": query, "variables": variables });
    let reply = api.send(None, &body).await.expect("the router answers");
    assert!(reply["data"]["login"]["token"].is_string(), "{reply}");
    api.environment.start_service("todos").expect("it starts");
    everything_works(&session).await;
}

fn hold_lock(api: &Arc<Api>, user_id: i64, seconds: u32) -> std::thread::JoinHandle<()> {
    let api = Arc::clone(api);
    std::thread::spawn(move || {
        let lock = format!("SELECT pg_advisory_lock({user_id}), pg_sleep({seconds})");
        api.sql("todos", &lock);
    })
}

pub async fn lock_conflict(api: Arc<Api>) {
    let session = api.user("locked").await;
    session.todos(0).await;
    let holder = hold_lock(&api, session.user_id, 6);
    pause(Duration::from_millis(500)).await;
    let arguments = json!({ "text": "late", "assignedDate": session.day_pure(0) });
    let problem = session.call("createTodo", arguments).await;
    let problem = problem.expect_err("the user is locked");
    assert!(problem.code == "CONFLICT", "{problem:?}");
    assert!(problem.message == CONFLICT_MESSAGE, "{problem:?}");
    holder.join().expect("the lock is released");
    session.add_todo("on time", 0).await;
    assert!(session.todos(0).await.len() == 1);
}

pub async fn graceful_shutdown(api: Arc<Api>) {
    let session = api.user("goodbye").await;
    session.todos(0).await;
    let _events = session.listen("todoEvents").await;
    let holder = hold_lock(&api, session.user_id, 3);
    pause(Duration::from_millis(500)).await;
    let request = session.add_todo("in flight", 0);
    let shutdown = async {
        pause(Duration::from_millis(500)).await;
        let started = now();
        api.environment.signal("todos", "-TERM");
        while api.environment.is_running("todos") {
            pause(Duration::from_millis(50)).await;
        }
        (now() - started).to_std().unwrap_or_default()
    };
    let (todo, elapsed) = tokio::join!(request, shutdown);
    assert!(todo["text"] == "in flight");
    println!("shutdown with a request in flight took {elapsed:?}");
    assert!(elapsed > Duration::from_secs(1) && elapsed < SHUTDOWN_MAX);
    holder.join().expect("the lock is released");
    let connections = "SELECT count(*) FROM pg_stat_activity WHERE datname = 'todos' \
         AND pid <> pg_backend_pid()";
    assert!(api.sql("postgres", connections).trim() == "0");
    api.environment.start_service("todos").expect("it starts");
    everything_works(&session).await;
    assert!(session.todos(0).await.len() == 1);
}

pub async fn debug_logging(api: Arc<Api>) {
    for service in SERVICES {
        let log = std::fs::read_to_string(api.environment.log_path_pure(service));
        let log = log.expect("the log exists");
        assert!(log.is_empty(), "{service} logged {log}");
    }
    for service in SERVICES {
        api.environment.stop_one(service, "-TERM");
        let debug = [("DEBUG", "true".to_owned())];
        let started = api.environment.start_copy(service, service, &debug);
        started.expect("it starts");
        let ready = api.environment.wait_for_service(service).await;
        ready.expect("it becomes ready");
    }
    let session = api.user("debugging").await;
    let mut events = session.listen("todoEvents").await;
    session.add_todo("private words", 0).await;
    assert!(events.next(Duration::from_secs(10)).await.is_some());
    let item = json!({ "listName": "private words" });
    session.ok("createLaterList", item).await;
    session
        .ok("createRoutine", json!({ "name": "private words" }))
        .await;
    let reset = json!({ "email": session.email });
    api.call(None, "requestPasswordReset", reset)
        .await
        .expect("it is accepted");
    let mails = api.wait_for_emails(&session.email, 2).await;
    api.environment.stop_one("postgres", "-INT");
    let arguments = json!({ "text": "private words", "assignedDate": session.day_pure(0) });
    assert!(session.call("createTodo", arguments).await.is_err());
    api.environment
        .start_postgres()
        .await
        .expect("the database starts");
    everything_works(&session).await;
    let secrets = [
        PASSWORD.to_owned(),
        "private words".to_owned(),
        session.token.clone(),
        token_pure(&mails[0]),
        token_pure(&mails[1]),
        "PRIVATE KEY".to_owned(),
    ];
    for service in SERVICES {
        let log = std::fs::read_to_string(api.environment.log_path_pure(service));
        let log = log.expect("the log exists");
        assert!(!log.is_empty(), "{service} logs nothing when debugging");
        for secret in &secrets {
            assert!(!log.contains(secret.as_str()), "{service} logged a secret");
        }
    }
}
