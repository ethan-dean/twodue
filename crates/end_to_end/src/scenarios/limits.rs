use foundation::hub::SUBSCRIPTIONS_PER_USER_MAX;
use futures::StreamExt;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, client_async};
use workbench::environment::SERVICES;

use crate::api::{Api, Session, now, pause};
use crate::listener::{Socket, open, open_on, receive, send};
use crate::schema::definitions_pure;

const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const BULKY_BYTES: usize = 50_000;
const BULKY_EVENTS: u32 = 300;
const STUCK_RECEIVE_BYTES: u32 = 4096;

pub fn service_port_pure(api: &Api, service: &str) -> u16 {
    let index = SERVICES.iter().position(|name| *name == service);
    let offset = u16::try_from(index.expect("the service exists")).expect("services are few");
    api.environment.port_base + offset + 1
}

pub async fn schemas(api: Arc<Api>) {
    for service in SERVICES {
        let url = format!(
            "http://127.0.0.1:{}/schema",
            service_port_pure(&api, service)
        );
        let live = api.http.get(url).send().await.expect("the service answers");
        let live = definitions_pure(&live.text().await.expect("the schema is text"));
        let path = format!("docs/api/{service}.graphql");
        let written = std::fs::read_to_string(api.environment.root.join(path));
        let written = definitions_pure(&written.expect("the contract is readable"));
        assert!(!written.is_empty());
        for (name, lines) in &written {
            let found = live.get(name);
            assert!(
                found == Some(lines),
                "{service} {name}: {found:?} is not {lines:?}"
            );
        }
        for name in live.keys() {
            assert!(written.contains_key(name), "{service} has an extra {name}");
        }
    }
}

pub async fn health(api: Arc<Api>) {
    for service in SERVICES {
        for path in ["live", "ready"] {
            let port = service_port_pure(&api, service);
            let url = format!("http://127.0.0.1:{port}/health/{path}");
            let reply = api.http.get(url).send().await.expect("the service answers");
            assert!(reply.status().is_success(), "{service} {path}");
        }
    }
}

fn direct_payload_pure(session: &Session) -> Value {
    json!({ "x-user-id": session.user_id.to_string() })
}

fn subscribe_pure(id: &str) -> Value {
    let query = "subscription { todoEvents { type data { dates } } }";
    json!({ "id": id, "type": "subscribe", "payload": { "query": query } })
}

pub async fn subscription_limit(api: Arc<Api>) {
    let session = api.user("greedy").await;
    let port = service_port_pure(&api, "todos");
    let url = format!("ws://127.0.0.1:{port}/ws");
    let mut socket = open(&url, direct_payload_pure(&session))
        .await
        .expect("it opens");
    for id in 0..=SUBSCRIPTIONS_PER_USER_MAX {
        send(&mut socket, subscribe_pure(&id.to_string()))
            .await
            .expect("it is sent");
    }
    let reply = receive(&mut socket, REPLY_TIMEOUT)
        .await
        .expect("a refusal arrives");
    let error = &reply["payload"]["errors"][0];
    assert!(error["message"] == "Too many open subscriptions", "{reply}");
    api.see(|seen| {
        seen.messages
            .insert("Too many open subscriptions".to_owned());
    });
    assert!(error["extensions"]["code"] == "BAD_REQUEST", "{reply}");
}

async fn stuck_socket(url: &str, port: u16, payload: Value) -> Socket {
    let socket = TcpSocket::new_v4().expect("a socket opens");
    socket
        .set_recv_buffer_size(STUCK_RECEIVE_BYTES)
        .expect("the buffer shrinks");
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let stream: TcpStream = socket.connect(address).await.expect("it connects");
    let mut request = url.into_client_request().expect("a valid address");
    let protocol = "graphql-transport-ws".parse().expect("a header value");
    request
        .headers_mut()
        .insert("sec-websocket-protocol", protocol);
    let connected = client_async(request, MaybeTlsStream::Plain(stream)).await;
    let (socket, _) = connected.expect("the handshake works");
    open_on(socket, payload).await.expect("it opens")
}

async fn never_reads(api: &Api, session: &Session, port: u16, payload: Value) -> u32 {
    let url = format!("ws://127.0.0.1:{port}/ws");
    let mut stuck = stuck_socket(&url, port, payload).await;
    let bulky = "x".repeat(BULKY_BYTES);
    send(&mut stuck, subscribe_pure(&bulky))
        .await
        .expect("it is sent");
    let mut healthy = session.listen("todoEvents").await;
    let mut slowest = Duration::ZERO;
    for _ in 0..BULKY_EVENTS {
        let started = now();
        session.add_todo("event", 0).await;
        assert!(healthy.next(REPLY_TIMEOUT).await.is_some());
        let elapsed = (now() - started).to_std().unwrap_or_default();
        slowest = slowest.max(elapsed);
    }
    assert!(
        slowest < Duration::from_secs(5),
        "an event took {slowest:?}"
    );
    assert!(api.environment.is_running("todos"));
    pause(foundation::socket::SEND_TIMEOUT + Duration::from_secs(2)).await;
    let mut received = 0;
    while let Some(Ok(message)) = stuck.next().await {
        received += u32::from(message.is_text());
    }
    received
}

pub async fn stuck_at_service(api: Arc<Api>) {
    let session = api.user("stuck").await;
    let port = service_port_pure(&api, "todos");
    let received = never_reads(&api, &session, port, direct_payload_pure(&session)).await;
    assert!(
        received < BULKY_EVENTS,
        "the stuck subscriber received everything"
    );
}

pub async fn stuck_at_router(api: Arc<Api>) {
    let session = api.user("stuckrouter").await;
    let payload = json!({ "Authorization": format!("Bearer {}", session.token) });
    let url = api.socket_url_pure();
    let port = api.environment.open_router_port_pure();
    let mut stuck = stuck_socket(&url, port, payload).await;
    send(&mut stuck, subscribe_pure(&"x".repeat(BULKY_BYTES)))
        .await
        .expect("it is sent");
    let mut healthy = session.listen("todoEvents").await;
    for _ in 0..BULKY_EVENTS {
        session.add_todo("event", 0).await;
        assert!(healthy.next(REPLY_TIMEOUT).await.is_some());
    }
}

pub async fn second_instance(api: Arc<Api>) {
    let session = api.user("copies").await;
    let other = api.user("copiesother").await;
    let http = api.environment.port_base + 16;
    let grpc = api.environment.port_base + 17;
    let settings = [
        ("TODOS_HTTP_ADDRESS", format!("127.0.0.1:{http}")),
        ("TODOS_GRPC_ADDRESS", format!("127.0.0.1:{grpc}")),
    ];
    let started = api.environment.start_copy("todos-copy", "todos", &settings);
    started.expect("the copy starts");
    let url = format!("ws://127.0.0.1:{http}/ws");
    let mut sockets = Vec::new();
    for user in [&session, &other] {
        let mut socket = None;
        for _ in 0..100 {
            socket = open(&url, direct_payload_pure(user)).await.ok();
            if socket.is_some() {
                break;
            }
            pause(Duration::from_millis(100)).await;
        }
        let mut socket = socket.expect("the copy accepts sockets");
        send(&mut socket, subscribe_pure("1"))
            .await
            .expect("it is sent");
        sockets.push(socket);
    }
    let mut first = session.listen("todoEvents").await;
    for _ in 0..20 {
        session.add_todo("shared", 1).await;
    }
    let mut delivered = 0;
    while delivered < 20 {
        let event = receive(&mut sockets[0], REPLY_TIMEOUT).await;
        let event = event.unwrap_or_else(|| panic!("the second copy delivered {delivered}"));
        let date = &event["payload"]["data"]["todoEvents"]["data"]["dates"][0];
        delivered += u32::from(*date == session.day_pure(1));
    }
    for _ in 0..20 {
        let event = first
            .next(REPLY_TIMEOUT)
            .await
            .expect("the first copy delivers");
        assert!(event["data"]["dates"][0] == session.day_pure(1));
    }
    let leaked = receive(&mut sockets[1], Duration::from_millis(500)).await;
    assert!(leaked.is_none(), "{leaked:?}");
    api.environment.stop_one("todos-copy", "-TERM");
}

pub async fn deleted_account(api: Arc<Api>) {
    let session = api.user("deleted").await;
    let delete = format!("DELETE FROM users WHERE id = {}", session.user_id);
    api.sql("identity", &delete);
    session.fails("me", json!({}), "User not found").await;
}

pub async fn outbox_empties(api: Arc<Api>) {
    for service in SERVICES {
        let mut left = String::new();
        for _ in 0..100 {
            left = api.sql(service, "SELECT count(*) FROM outbox_events");
            if left.trim() == "0" {
                break;
            }
            pause(Duration::from_millis(100)).await;
        }
        assert!(left.trim() == "0", "{service} still holds {left} events");
    }
}
