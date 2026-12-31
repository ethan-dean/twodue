use futures::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::api::{Api, Session, pause};

const EVENT_TIMEOUT: Duration = Duration::from_secs(15);
const PROBE_TIMEOUT: Duration = Duration::from_millis(700);
const PROBES_MAX: u32 = 60;

pub type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct Listener {
    socket: Socket,
    operation: String,
}

pub async fn open(url: &str, payload: Value) -> Result<Socket, String> {
    let mut request = url
        .into_client_request()
        .map_err(|error| error.to_string())?;
    let protocol = "graphql-transport-ws".parse().expect("a header value");
    request
        .headers_mut()
        .insert("sec-websocket-protocol", protocol);
    let connected = connect_async(request).await;
    let (socket, _) = connected.map_err(|error| error.to_string())?;
    open_on(socket, payload).await
}

pub async fn open_on(mut socket: Socket, payload: Value) -> Result<Socket, String> {
    send(
        &mut socket,
        json!({ "type": "connection_init", "payload": payload }),
    )
    .await?;
    match receive(&mut socket, EVENT_TIMEOUT).await {
        Some(message) if message["type"] == "connection_ack" => Ok(socket),
        other => Err(format!("no acknowledgement: {other:?}")),
    }
}

pub async fn send(socket: &mut Socket, message: Value) -> Result<(), String> {
    let sent = socket.send(Message::text(message.to_string())).await;
    sent.map_err(|error| error.to_string())
}

pub async fn receive(socket: &mut Socket, timeout: Duration) -> Option<Value> {
    let next = async {
        loop {
            let message = socket.next().await?.ok()?;
            let Message::Text(text) = message else {
                continue;
            };
            let value: Value = serde_json::from_str(&text).expect("messages are JSON");
            if value["type"] == "ping" {
                send(socket, json!({ "type": "pong" })).await.ok()?;
                continue;
            }
            return Some(value);
        }
    };
    tokio::select! {
        value = next => value,
        () = pause(timeout) => None,
    }
}

impl Api {
    pub fn socket_url_pure(&self) -> String {
        let url = self.environment.open_router_url_pure();
        format!("{}/ws", url.replacen("http", "ws", 1))
    }

    pub async fn subscribe(
        &self,
        token: Option<&str>,
        operation: &str,
    ) -> Result<Listener, String> {
        let payload = match token {
            Some(token) => json!({ "Authorization": format!("Bearer {token}") }),
            None => json!({}),
        };
        let mut socket = open(&self.socket_url_pure(), payload).await?;
        let query = self.schema.document_pure(operation, &[]);
        let message = json!({ "id": "1", "type": "subscribe", "payload": { "query": query } });
        send(&mut socket, message).await?;
        self.see(|seen| {
            seen.operations.insert(operation.to_owned());
        });
        Ok(Listener {
            socket,
            operation: operation.to_owned(),
        })
    }
}

impl Session {
    async fn probe(&self, operation: &str) {
        let name = "probe";
        let (create, remove, arguments) = match operation {
            "todoEvents" => {
                let arguments = json!({ "text": name, "assignedDate": "2001-01-01" });
                ("createTodo", "deleteTodo", arguments)
            }
            "laterListEvents" => (
                "createLaterList",
                "deleteLaterList",
                json!({ "listName": name }),
            ),
            _ => ("createRoutine", "deleteRoutine", json!({ "name": name })),
        };
        let created = self.ok(create, arguments).await;
        self.ok(remove, json!({ "id": created["id"] })).await;
    }

    pub async fn listen(&self, operation: &str) -> Listener {
        for _ in 0..PROBES_MAX {
            let listener = self.api.subscribe(Some(&self.token), operation).await;
            let Ok(mut listener) = listener else {
                pause(PROBE_TIMEOUT).await;
                continue;
            };
            self.probe(operation).await;
            if listener.next(PROBE_TIMEOUT).await.is_some() {
                while listener.next(PROBE_TIMEOUT).await.is_some() {}
                return listener;
            }
        }
        panic!("{operation} never became live");
    }
}

impl Listener {
    pub async fn next(&mut self, timeout: Duration) -> Option<Value> {
        let message = receive(&mut self.socket, timeout).await?;
        assert!(message["type"] == "next", "{message}");
        assert!(message["payload"]["errors"].is_null(), "{message}");
        Some(message["payload"]["data"][&self.operation].clone())
    }

    pub async fn refusal(&mut self) -> Value {
        let message = receive(&mut self.socket, EVENT_TIMEOUT).await;
        message.expect("the refusal arrives")
    }

    pub async fn expect(&mut self, expected: &[(&str, Value)]) {
        let mut left: Vec<(String, Value)> = expected
            .iter()
            .map(|(kind, data)| ((*kind).to_owned(), data.clone()))
            .collect();
        while !left.is_empty() {
            let event = self.next(EVENT_TIMEOUT).await;
            let event = event.unwrap_or_else(|| panic!("these events did not arrive: {left:?}"));
            let kind = event["type"].as_str().expect("events have a type");
            let position = left
                .iter()
                .position(|(name, data)| name == kind && *data == event["data"]);
            let position = position.unwrap_or_else(|| panic!("{event} is not one of {left:?}"));
            left.remove(position);
            let timestamp = event["timestamp"].as_str().expect("events have a time");
            assert!(timestamp.ends_with('Z'));
            assert!(event["version"].as_i64().is_some_and(|version| version > 0));
        }
    }

    pub async fn stays_quiet(&mut self) {
        let event = self.next(PROBE_TIMEOUT).await;
        assert!(event.is_none(), "an unexpected event arrived: {event:?}");
    }
}
