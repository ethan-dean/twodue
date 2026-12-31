use chrono::{DateTime, NaiveDate, Utc};
use foundation::fault::CONFLICT_MESSAGE;
use foundation::ports::Clock;
use foundation::real::SystemClock;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use workbench::environment::Environment;

use crate::schema::{Schema, schema_pure};

pub const PASSWORD: &str = "Passw0rd!";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(100);
const EMAIL_POLLS_MAX: u32 = 200;
pub const POLL_DELAY: Duration = Duration::from_millis(50);

#[derive(Default)]
pub struct Seen {
    pub operations: BTreeSet<String>,
    pub messages: BTreeSet<String>,
}

pub struct Api {
    pub environment: Environment,
    pub schema: Schema,
    pub seen: Mutex<Seen>,
    pub http: reqwest::Client,
    user_next: AtomicU32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    pub code: String,
}

pub async fn pause(delay: Duration) {
    SystemClock.sleep(delay).await;
}

pub fn now() -> DateTime<Utc> {
    SystemClock.now()
}

impl Api {
    pub fn new(environment: Environment) -> Arc<Self> {
        let sources = workbench::environment::SERVICES.map(|name| {
            let path = environment.root.join(format!("docs/api/{name}.graphql"));
            std::fs::read_to_string(path).expect("the contract is readable")
        });
        let http = reqwest::Client::builder().timeout(REQUEST_TIMEOUT).build();
        Arc::new(Self {
            environment,
            schema: schema_pure(&sources),
            seen: Mutex::new(Seen::default()),
            http: http.expect("the client starts"),
            user_next: AtomicU32::new(1),
        })
    }

    pub fn see(&self, note: impl FnOnce(&mut Seen)) {
        note(&mut self.seen.lock().expect("a panic ends the process"));
    }

    pub async fn send(&self, token: Option<&str>, body: &Value) -> Result<Value, String> {
        let url = format!("{}/graphql", self.environment.open_router_url_pure());
        let mut request = self.http.post(url).json(body);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let response = request.send().await.map_err(|error| error.to_string())?;
        response.json().await.map_err(|error| error.to_string())
    }

    pub async fn call(
        &self,
        token: Option<&str>,
        operation: &str,
        arguments: Value,
    ) -> Result<Value, Problem> {
        let names: Vec<&String> = arguments.as_object().expect("arguments").keys().collect();
        let query = self.schema.document_pure(operation, &names);
        let body = json!({ "query": query, "variables": arguments });
        let failed = |message: String| Problem {
            message,
            code: "TRANSPORT".to_owned(),
        };
        let reply = self.send(token, &body).await.map_err(failed)?;
        self.see(|seen| {
            seen.operations.insert(operation.to_owned());
        });
        let error = &reply["errors"][0];
        if error.is_null() {
            let result = reply["data"][operation].clone();
            if let Some(message) = result["message"].as_str() {
                self.see(|seen| {
                    seen.messages.insert(message.to_owned());
                });
            }
            return Ok(result);
        }
        let problem = Problem {
            message: error["message"].as_str().unwrap_or_default().to_owned(),
            code: error["extensions"]["code"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        };
        self.see(|seen| {
            seen.messages.insert(problem.message.clone());
        });
        Err(problem)
    }

    pub async fn emails(&self, to: &str) -> Vec<Value> {
        let url = format!("{}/emails?to={to}", self.environment.mailbox_url_pure());
        let request = self.http.get(url);
        let response = request.send().await.expect("the mailbox answers");
        response.json().await.expect("the mailbox lists emails")
    }

    pub async fn wait_for_emails(&self, to: &str, count: usize) -> Vec<Value> {
        for _ in 0..EMAIL_POLLS_MAX {
            let emails = self.emails(to).await;
            if emails.len() >= count {
                return emails;
            }
            pause(POLL_DELAY).await;
        }
        panic!("{to} did not receive {count} emails");
    }

    pub fn new_email(&self, tag: &str) -> String {
        let number = self.user_next.fetch_add(1, Ordering::Relaxed);
        format!("{tag}{number}@example.com")
    }

    pub async fn register(&self, email: &str, timezone: &str) {
        let arguments = json!({
            "email": email, "password": PASSWORD, "timezone": timezone,
        });
        let reply = self.call(None, "register", arguments).await;
        reply.unwrap_or_else(|problem| panic!("{email} did not register: {problem:?}"));
    }

    pub async fn user(self: &Arc<Self>, tag: &str) -> Session {
        self.user_in(tag, "UTC").await
    }

    pub async fn user_in(self: &Arc<Self>, tag: &str, timezone: &str) -> Session {
        let email = self.new_email(tag);
        self.register(&email, timezone).await;
        let emails = self.wait_for_emails(&email, 1).await;
        let token = token_pure(&emails[0]);
        let verified = self.call(None, "verifyEmail", json!({ "token": token }));
        verified.await.expect("the link works");
        let login = json!({ "email": email, "password": PASSWORD });
        let login = self.call(None, "login", login).await.expect("login works");
        let zone: chrono_tz::Tz = timezone.parse().expect("the zone exists");
        Session {
            api: Arc::clone(self),
            token: login["token"].as_str().expect("a token").to_owned(),
            user_id: login["user"]["id"].as_i64().expect("an id"),
            email,
            today: now().with_timezone(&zone).date_naive(),
            versions: Arc::default(),
        }
    }

    pub fn sql(&self, database: &str, statement: &str) -> String {
        let result = self.environment.psql(database, statement);
        result.unwrap_or_else(|error| panic!("{statement}: {error}"))
    }
}

pub fn token_pure(email: &Value) -> String {
    let html = email["html"].as_str().expect("emails have a body");
    let (_, rest) = html.split_once("?token=").expect("emails carry a link");
    let token = rest
        .split(|letter: char| !letter.is_ascii_hexdigit())
        .next();
    token.expect("links end with a token").to_owned()
}

#[derive(Clone, Copy)]
enum Area {
    Todos,
    Lists,
    Routines,
}

type Versions = [tokio::sync::Mutex<Option<i64>>; 3];

fn area_pure(operation: &str) -> Option<Area> {
    if operation.contains("aterList") {
        return Some(Area::Lists);
    }
    if operation.contains("outine") {
        return Some(Area::Routines);
    }
    (operation == "todos" || operation.contains("Todo")).then_some(Area::Todos)
}

fn area_read_pure(area: Area) -> (&'static str, Value) {
    match area {
        Area::Todos => ("todos", json!({ "date": "2001-01-01" })),
        Area::Lists => ("laterLists", json!({})),
        Area::Routines => ("routines", json!({})),
    }
}

#[derive(Clone)]
pub struct Session {
    pub api: Arc<Api>,
    pub token: String,
    pub user_id: i64,
    pub email: String,
    pub today: NaiveDate,
    versions: Arc<Versions>,
}

impl Session {
    pub fn on_another_device(&self) -> Self {
        Self {
            versions: Arc::default(),
            ..self.clone()
        }
    }

    pub async fn raw(&self, operation: &str, arguments: Value) -> Result<Value, Problem> {
        self.api.call(Some(&self.token), operation, arguments).await
    }

    async fn read(&self, area: Area, name: &str, arguments: Value) -> Result<Value, Problem> {
        let read = self.raw(name, arguments).await?;
        let version = read["version"].as_i64().expect("reads have a version");
        let mut known = self.versions[area as usize].lock().await;
        *known = (*known).max(Some(version));
        Ok(read["data"].clone())
    }

    async fn known_version(&self, area: Area, known: Option<i64>) -> Result<i64, Problem> {
        if let Some(version) = known {
            return Ok(version);
        }
        let (name, arguments) = area_read_pure(area);
        let read = self.raw(name, arguments).await?;
        Ok(read["version"].as_i64().expect("reads have a version"))
    }

    async fn edit(&self, area: Area, name: &str, mut arguments: Value) -> Result<Value, Problem> {
        let mut known = self.versions[area as usize].lock().await;
        let version = self.known_version(area, *known).await? + 1;
        arguments["version"] = json!(version);
        *known = None;
        let outcome = self.raw(name, arguments).await;
        match &outcome {
            Ok(_) => *known = Some(version),
            Err(problem) if problem.code == "BAD_REQUEST" => *known = Some(version - 1),
            Err(_) => {}
        }
        outcome
    }

    pub async fn call(&self, operation: &str, arguments: Value) -> Result<Value, Problem> {
        let Some(area) = area_pure(operation) else {
            if operation == "importData" {
                for known in self.versions.iter() {
                    *known.lock().await = None;
                }
            }
            return self.raw(operation, arguments).await;
        };
        let (_, field) = self.api.schema.operation_pure(operation);
        if field.arguments.contains_key("version") {
            return self.edit(area, operation, arguments).await;
        }
        self.read(area, operation, arguments).await
    }

    pub async fn conflicts(&self, operation: &str, arguments: Value) {
        let problem = self.raw(operation, arguments).await;
        let problem = problem.expect_err("the version is wrong");
        assert!(problem.code == "CONFLICT", "{operation}: {problem:?}");
        assert!(problem.message == CONFLICT_MESSAGE, "{problem:?}");
    }

    pub async fn ok(&self, operation: &str, arguments: Value) -> Value {
        let shown = arguments.to_string();
        let reply = self.call(operation, arguments).await;
        reply.unwrap_or_else(|problem| {
            let shown: String = shown.chars().take(300).collect();
            panic!("{operation} {shown} failed: {problem:?}")
        })
    }

    pub async fn fails(&self, operation: &str, arguments: Value, message: &str) {
        let shown: String = arguments.to_string().chars().take(300).collect();
        match self.call(operation, arguments).await {
            Ok(reply) => panic!("{operation} {shown} succeeded with {reply}, not {message}"),
            Err(problem) => {
                assert!(
                    problem.message == message,
                    "{operation} {shown}: {problem:?}"
                );
                assert!(problem.code == "BAD_REQUEST", "{problem:?}");
            }
        }
    }

    pub fn day_pure(&self, offset: i64) -> String {
        (self.today + chrono::TimeDelta::days(offset)).to_string()
    }

    pub async fn todos(&self, offset: i64) -> Vec<Value> {
        let todos = self
            .ok("todos", json!({ "date": self.day_pure(offset) }))
            .await;
        todos.as_array().expect("a list").clone()
    }

    pub async fn add_todo(&self, text: &str, offset: i64) -> Value {
        let arguments = json!({ "text": text, "assignedDate": self.day_pure(offset) });
        self.ok("createTodo", arguments).await
    }
}

pub fn texts_pure(items: &[Value], key: &str) -> Vec<String> {
    let texts = items.iter().map(|item| item[key].as_str());
    texts.map(|text| text.expect("a text").to_owned()).collect()
}
