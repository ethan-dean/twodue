#![allow(clippy::disallowed_methods)]

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures::future::BoxFuture;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;

use crate::fault::Fault;
use crate::outbox::{RELAY_EVENTS_MAX, RELAY_INTERVAL, relay_batch};
use crate::ports::EventPublisher;
use crate::postgres::Database;
use crate::settings::{SettingError, Settings};

pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(60);
const STARTUP_RETRY_DELAY: Duration = Duration::from_millis(250);
const REQUESTS_MAX: usize = 512;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const GRPC_CONCURRENCY_MAX: usize = 64;
const GRPC_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

pub struct Service {
    pub name: &'static str,
    pub http: Router,
    pub http_address: SocketAddr,
    pub grpc: tonic::service::Routes,
    pub grpc_address: SocketAddr,
    pub database: Database,
    pub loops: Vec<BoxFuture<'static, ()>>,
    pub close_subscriptions: Arc<dyn Fn() + Send + Sync>,
}

pub fn exit_on_error<Value>(name: &str, result: Result<Value, impl Into<String>>) -> Value {
    match result {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{name}: {}", error.into());
            std::process::exit(1)
        }
    }
}

pub async fn migrate_when_ready(
    database: &Database,
    migrator: &sqlx::migrate::Migrator,
) -> Result<(), Fault> {
    let connect = async {
        while !database.ping().await {
            tokio::time::sleep(STARTUP_RETRY_DELAY).await;
        }
    };
    if tokio::time::timeout(STARTUP_TIMEOUT, connect)
        .await
        .is_err()
    {
        return Err(Fault::internal_pure("the database is not reachable"));
    }
    database.migrate(migrator).await
}

pub async fn relay_loop(database: Database, publisher: Arc<dyn EventPublisher>) {
    loop {
        match relay_batch(&database, publisher.as_ref()).await {
            Ok(count) if count == RELAY_EVENTS_MAX => continue,
            Ok(_) => {}
            Err(fault) => {
                tracing::debug!(?fault, "outbox relay failed");
                tokio::time::sleep(RELAY_INTERVAL).await;
            }
        }
        let _ = tokio::time::timeout(RELAY_INTERVAL, database.committed.notified()).await;
    }
}

async fn limit_requests(
    State(requests): State<Arc<Semaphore>>,
    request: Request,
    next: Next,
) -> Response {
    let Ok(_permit) = requests.try_acquire() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    match tokio::time::timeout(REQUEST_TIMEOUT, next.run(request)).await {
        Ok(response) => response,
        Err(_) => StatusCode::GATEWAY_TIMEOUT.into_response(),
    }
}

fn with_health(http: Router, database: Database) -> Router {
    let ready = move || async move {
        if database.ping().await {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        }
    };
    let requests_max = Arc::new(Semaphore::new(REQUESTS_MAX));
    http.layer(from_fn_with_state(requests_max, limit_requests))
        .route("/health/live", get(|| async { StatusCode::OK }))
        .route("/health/ready", get(ready))
}

async fn wait_for_signal() {
    let mut terminate = signal(SignalKind::terminate()).expect("signals are available");
    let mut interrupt = signal(SignalKind::interrupt()).expect("signals are available");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
}

async fn wait_for_stop(mut stop: watch::Receiver<bool>) {
    let _ = stop.wait_for(|stopping| *stopping).await;
}

pub async fn serve(service: Service) -> Result<(), Fault> {
    let http = with_health(service.http, service.database.clone());
    let listener = TcpListener::bind(service.http_address)
        .await
        .map_err(Fault::internal_pure)?;
    let (stop_sender, stop) = watch::channel(false);
    let mut servers: JoinSet<Result<(), Fault>> = JoinSet::new();
    let http_stop = wait_for_stop(stop.clone());
    servers.spawn(async move {
        let server = axum::serve(listener, http).with_graceful_shutdown(http_stop);
        server.await.map_err(Fault::internal_pure)
    });
    let grpc_stop = wait_for_stop(stop);
    servers.spawn(async move {
        tonic::transport::Server::builder()
            .concurrency_limit_per_connection(GRPC_CONCURRENCY_MAX)
            .timeout(GRPC_REQUEST_TIMEOUT)
            .add_routes(service.grpc)
            .serve_with_shutdown(service.grpc_address, grpc_stop)
            .await
            .map_err(Fault::internal_pure)
    });
    let mut loops = JoinSet::new();
    for background in service.loops {
        loops.spawn(background);
    }
    let failure = tokio::select! {
        () = wait_for_signal() => None,
        result = servers.join_next() => Some(result),
    };
    let _ = stop_sender.send(true);
    (service.close_subscriptions)();
    let drain = async { while servers.join_next().await.is_some() {} };
    let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, drain).await;
    loops.abort_all();
    let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, service.database.close()).await;
    match failure {
        None => Ok(()),
        Some(result) => Err(Fault::internal_pure(format!(
            "{} stopped: {result:?}",
            service.name
        ))),
    }
}

pub struct Common {
    pub http_address: SocketAddr,
    pub grpc_address: SocketAddr,
    pub database_url: String,
    pub database_connections_max: u32,
    pub nats_url: String,
    pub debug: bool,
}

impl Common {
    pub fn read_pure(settings: &Settings, prefix: &str) -> Result<Self, SettingError> {
        assert!(!prefix.is_empty());
        let schemes = ["postgres", "postgresql"];
        Ok(Self {
            http_address: settings.address_pure(&format!("{prefix}_HTTP_ADDRESS"))?,
            grpc_address: settings.address_pure(&format!("{prefix}_GRPC_ADDRESS"))?,
            database_url: settings.url_pure(&format!("{prefix}_DATABASE_URL"), &schemes)?,
            database_connections_max: settings.count_pure("DATABASE_CONNECTIONS_MAX", 2, 100)?,
            nats_url: settings.url_pure("NATS_URL", &["nats"])?,
            debug: settings.flag_pure("DEBUG")?,
        })
    }
}
