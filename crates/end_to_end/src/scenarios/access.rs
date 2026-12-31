use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::api::{Api, PASSWORD, Session, now};
use crate::listener::{Listener, open, receive, send};

const PUBLIC: [&str; 5] = [
    "login",
    "register",
    "requestPasswordReset",
    "resetPassword",
    "verifyEmail",
];
const SUBSCRIPTIONS: [&str; 3] = ["todoEvents", "laterListEvents", "routineEvents"];
const OWNED_OPERATIONS_MIN: usize = 35;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const EVENT_DELAY: Duration = Duration::from_millis(700);
const EVENT_ATTEMPTS_MAX: u32 = 20;

struct Property {
    todo: Value,
    series: Value,
    list: Value,
    item: Value,
    routine: Value,
    step: Value,
    run: Value,
}

async fn property(session: &Session) -> Property {
    let todo = session.add_todo("mine every day", 0).await;
    let list = session
        .ok("createLaterList", json!({ "listName": "mine" }))
        .await;
    let item = json!({ "listId": list["id"], "text": "mine" });
    let item = session.ok("createLaterListTodo", item).await;
    let routine = session.ok("createRoutine", json!({ "name": "mine" })).await;
    let step = json!({ "routineId": routine["id"], "text": "mine" });
    let step = session.ok("createRoutineStep", step).await;
    let run = session
        .ok("startRoutine", json!({ "routineId": routine["id"] }))
        .await;
    Property {
        series: todo["recurringTodoId"].clone(),
        todo: todo["id"].clone(),
        list: list["id"].clone(),
        item: item["id"].clone(),
        routine: routine["id"].clone(),
        step: step["id"].clone(),
        run: run["id"].clone(),
    }
}

fn argument_pure(operation: &str, name: &str, today: &str, property: &Property) -> Value {
    match name {
        "id" if operation.contains("LaterListTodo") => property.item.clone(),
        "id" if operation.contains("LaterList") => property.list.clone(),
        "id" if operation.contains("outine") => property.routine.clone(),
        "id" => property.todo.clone(),
        "listId" => property.list.clone(),
        "routineId" => property.routine.clone(),
        "stepId" => property.step.clone(),
        "completionId" => property.run.clone(),
        "recurringTodoId" => property.series.clone(),
        "position" => json!(0),
        "action" => json!("skip"),
        "timezone" => json!("UTC"),
        "format" => json!("TODUE"),
        "data" => json!({}),
        "text" | "listName" | "name" => json!("stolen"),
        _ => json!(today),
    }
}

fn arguments_pure(api: &Api, operation: &str, today: &str, property: &Property) -> Value {
    let (_, field) = api.schema.operation_pure(operation);
    let required = field
        .arguments
        .iter()
        .filter(|(name, kind)| kind.ends_with('!') && *name != "version");
    let arguments: BTreeMap<&String, Value> = required
        .map(|(name, _)| (name, argument_pure(operation, name, today, property)))
        .collect();
    json!(arguments)
}

fn refusal_pure(arguments: &Value) -> Option<&'static str> {
    let has = |name: &str| !arguments[name].is_null();
    if has("recurringTodoId") {
        return Some("Unauthorized access");
    }
    if has("completionId") {
        return Some("Unauthorized access to completion");
    }
    if has("routineId") {
        return Some("Unauthorized access to routine");
    }
    has("listId").then_some("Unauthorized access to list")
}

fn refusal_by_id_pure(operation: &str) -> &'static str {
    if operation.contains("LaterList") {
        return "Unauthorized access to list";
    }
    if operation.contains("outine") {
        return "Unauthorized access to routine";
    }
    "Unauthorized access to todo"
}

async fn contents(session: &Session) -> Value {
    let mut export = session.ok("exportData", json!({})).await;
    export["exportedAt"] = Value::Null;
    export
}

async fn listeners(session: &Session) -> Vec<Listener> {
    let mut listeners = Vec::new();
    for operation in SUBSCRIPTIONS {
        listeners.push(session.listen(operation).await);
    }
    listeners
}

pub async fn isolation(api: Arc<Api>) {
    let owner = api.user("owner").await;
    let thief = api.user("thief").await;
    let property = property(&owner).await;
    let before = contents(&owner).await;
    let active = json!({ "routineId": property.routine });
    let run = owner.ok("activeRoutineExecution", active.clone()).await;
    let mut owner_events = listeners(&owner).await;
    let mut attempts = 0;
    for operation in api.schema.operation_names_pure() {
        let arguments = arguments_pure(&api, &operation, &thief.day_pure(0), &property);
        let by_id = (!arguments["id"].is_null()).then(|| refusal_by_id_pure(&operation));
        if let Some(message) = refusal_pure(&arguments).or(by_id) {
            thief.fails(&operation, arguments, message).await;
            attempts += 1;
        }
    }
    assert!(attempts >= OWNED_OPERATIONS_MIN, "only {attempts} attempts");
    assert!(contents(&owner).await == before);
    assert!(owner.ok("activeRoutineExecution", active).await == run);
    for events in &mut owner_events {
        events.stays_quiet().await;
    }
    mixed_property(&thief, &property).await;
    let (operations, empty) = (["laterLists", "routines"], json!([]));
    thief
        .ok("deleteLaterList", json!({ "id": thief_list(&thief).await }))
        .await;
    assert!(thief.ok(operations[0], json!({})).await == empty);
    assert!(thief.todos(0).await.is_empty());
    let mut thief_events = listeners(&thief).await;
    owner
        .ok("completeTodo", json!({ "id": property.todo }))
        .await;
    owner
        .ok("deleteLaterList", json!({ "id": property.list }))
        .await;
    owner
        .ok("deleteRoutine", json!({ "id": property.routine }))
        .await;
    for events in &mut owner_events {
        assert!(
            events
                .next(std::time::Duration::from_secs(15))
                .await
                .is_some()
        );
    }
    for events in &mut thief_events {
        events.stays_quiet().await;
    }
}

async fn thief_list(thief: &Session) -> Value {
    thief.ok("laterLists", json!({})).await[0]["id"].clone()
}

async fn mixed_property(thief: &Session, property: &Property) {
    let list = thief
        .ok("createLaterList", json!({ "listName": "own" }))
        .await;
    let arguments = json!({ "listId": list["id"], "id": property.item });
    let message = "Todo does not belong to this list";
    thief.fails("deleteLaterListTodo", arguments, message).await;
    let routine = thief.ok("createRoutine", json!({ "name": "own" })).await;
    let arguments = json!({ "routineId": routine["id"], "stepId": property.step });
    let message = "Step does not belong to this routine";
    thief.fails("deleteRoutineStep", arguments, message).await;
    let run = thief
        .ok("startRoutine", json!({ "routineId": routine["id"] }))
        .await;
    let arguments = json!({
        "completionId": run["id"], "stepId": property.step, "action": "complete",
    });
    let message = "Step completion not found";
    thief.fails("completeRoutineStep", arguments, message).await;
}

pub async fn anonymous(api: Arc<Api>) {
    let owner = api.user("nobody").await;
    let property = property(&owner).await;
    for operation in api.schema.operation_names_pure() {
        if PUBLIC.contains(&operation.as_str()) || SUBSCRIPTIONS.contains(&operation.as_str()) {
            continue;
        }
        let mut arguments = arguments_pure(&api, &operation, &owner.day_pure(0), &property);
        let (_, field) = api.schema.operation_pure(&operation);
        if field.arguments.contains_key("version") {
            arguments["version"] = json!(1);
        }
        let outcome = api.call(None, &operation, arguments).await;
        let problem = outcome.expect_err("a token is needed");
        assert!(
            problem.code == "UNAUTHENTICATED",
            "{operation}: {problem:?}"
        );
        assert!(problem.message == "Authentication required", "{problem:?}");
    }
    for operation in SUBSCRIPTIONS {
        for token in [None, Some("garbage")] {
            let mut listener = api.subscribe(token, operation).await.expect("it connects");
            let refusal = listener.refusal().await;
            let error = &refusal["payload"]["errors"][0];
            assert!(refusal["type"] == "next", "{refusal}");
            assert!(error["message"] == "Authentication required", "{refusal}");
            assert!(
                error["extensions"]["code"] == "UNAUTHENTICATED",
                "{refusal}"
            );
            assert!(listener.refusal().await["type"] == "complete");
        }
    }
}

fn token_with(api: &Api, key_id: &str, session: &Session, lifetime_seconds: i64) -> String {
    let path = &api.environment.variables["IDENTITY_SIGNING_KEY_FILE"];
    let key = std::fs::read(path).expect("the key exists");
    let key = jsonwebtoken::EncodingKey::from_rsa_pem(&key).expect("the key is valid");
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
    header.kid = Some(key_id.to_owned());
    let issued_at = now().timestamp() - 7200;
    let claims = json!({
        "sub": session.user_id.to_string(),
        "iat": issued_at,
        "exp": issued_at + 7200 + lifetime_seconds,
    });
    jsonwebtoken::encode(&header, &claims, &key).expect("the token is signed")
}

pub async fn tokens(api: Arc<Api>) {
    let session = api.user("tokens").await;
    let url = format!("{}/jwks", api.environment.url_pure(1));
    let keys = api.http.get(url).send().await.expect("the keys are served");
    let keys: Value = keys.json().await.expect("the keys are JSON");
    let key = keys["keys"][0].as_object().expect("a key");
    for secret in ["d", "p", "q", "dp", "dq", "qi", "k"] {
        assert!(!key.contains_key(secret));
    }
    let key_id = key["kid"].as_str().expect("a key id");
    let me = |token: String| {
        let api = Arc::clone(&api);
        async move { api.call(Some(&token), "me", json!({})).await }
    };
    assert!(me(token_with(&api, key_id, &session, 600)).await.is_ok());
    let expired = token_with(&api, key_id, &session, -600);
    let (head, _) = session.token.rsplit_once('.').expect("tokens have parts");
    for token in [
        expired.clone(),
        format!("{head}.AAAA"),
        "garbage".to_owned(),
    ] {
        let problem = me(token).await.expect_err("the token is not valid");
        assert!(problem.code == "UNAUTHENTICATED", "{problem:?}");
    }
    let login = json!({ "email": session.email, "password": PASSWORD });
    assert!(api.call(Some(&expired), "login", login).await.is_ok());
    let url = format!("{}/graphql", api.environment.open_router_url_pure());
    let request = api
        .http
        .post(url)
        .header("x-user-id", session.user_id.to_string());
    let request = request.json(&json!({ "query": "{ me { id } }" }));
    let reply = request.send().await.expect("the router answers");
    let reply: Value = reply.json().await.expect("the answer is JSON");
    assert!(
        reply["errors"][0]["extensions"]["code"] == "UNAUTHENTICATED",
        "{reply}"
    );
}

fn listed_operations(api: &Api) -> Vec<(String, String)> {
    let path = api.environment.root.join("router/operations.json");
    let source = std::fs::read_to_string(path).expect("the list is readable");
    let listed: Value = serde_json::from_str(&source).expect("the list is JSON");
    let listed = listed.as_object().expect("the list maps ids to queries");
    let pairs = listed.iter().map(|(id, text)| {
        let text = text.as_str().expect("queries are text");
        (id.clone(), text.to_owned())
    });
    pairs.collect()
}

fn listed_id_pure(listed: &[(String, String)], start: &str) -> String {
    let found = listed.iter().find(|(_, text)| text.starts_with(start));
    let (id, _) = found.unwrap_or_else(|| panic!("{start} is listed"));
    id.clone()
}

pub async fn only_listed_operations(api: Arc<Api>) {
    let session = api.user("listed").await;
    let listed = listed_operations(&api);
    let address = api.environment.url_pure(0);
    let ask = async |body: Value| -> Value {
        let request = api.http.post(format!("{address}/graphql")).json(&body);
        let request = request.bearer_auth(&session.token);
        let reply = request.send().await.expect("the router answers");
        reply.json().await.expect("the answer is JSON")
    };
    let raw = "{ me { id } }";
    for (body, code) in [
        (json!({ "query": raw }), "PERSISTED_DOCUMENT_ID_REQUIRED"),
        (
            json!({ "query": raw, "extensions": { "id": "unknown" } }),
            "PERSISTED_DOCUMENT_NOT_FOUND",
        ),
    ] {
        let reply = ask(body).await;
        assert!(reply["errors"][0]["extensions"]["code"] == code, "{reply}");
        assert!(reply["data"].is_null(), "{reply}");
    }
    let id = listed_id_pure(&listed, "query me ");
    let reply = ask(json!({ "query": "{ timezones }", "extensions": { "id": id } })).await;
    assert!(reply["data"]["me"]["id"] == session.user_id, "{reply}");
    assert!(reply["data"]["timezones"].is_null(), "{reply}");
    only_listed_subscriptions(&session, &address, &listed).await;
}

async fn only_listed_subscriptions(session: &Session, address: &str, listed: &[(String, String)]) {
    let url = format!("{}/ws", address.replacen("http", "ws", 1));
    let payload = json!({ "Authorization": format!("Bearer {}", session.token) });
    let mut socket = open(&url, payload).await.expect("the socket opens");
    let raw = json!({ "query": "subscription { todoEvents { type } }" });
    let raw = json!({ "id": "raw", "type": "subscribe", "payload": raw });
    send(&mut socket, raw).await.expect("it is sent");
    let refused = receive(&mut socket, REPLY_TIMEOUT)
        .await
        .expect("a refusal");
    assert!(
        refused
            .to_string()
            .contains("PERSISTED_DOCUMENT_ID_REQUIRED"),
        "{refused}"
    );
    let id = listed_id_pure(listed, "subscription todoEvents ");
    let payload = json!({ "extensions": { "id": id } });
    let subscribe = json!({ "id": "listed", "type": "subscribe", "payload": payload });
    send(&mut socket, subscribe).await.expect("it is sent");
    for _ in 0..EVENT_ATTEMPTS_MAX {
        session.add_todo("listed", 0).await;
        let Some(message) = receive(&mut socket, EVENT_DELAY).await else {
            continue;
        };
        if message["id"] == "listed" {
            assert!(message["type"] == "next", "{message}");
            return;
        }
    }
    panic!("the listed subscription never became live");
}
