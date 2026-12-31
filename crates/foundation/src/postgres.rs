use async_trait::async_trait;
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use sqlx::{Postgres, Row, Transaction};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

use crate::fault::Fault;
use crate::outbox::{OutboxClaim, OutboxEvent, OutboxStore};

const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const LIFETIME_MAX: Duration = Duration::from_secs(1800);
const LOCK_TIMEOUT: &str = "4s";
const STATEMENT_TIMEOUT: &str = "30s";
const TRANSACTION_IDLE_TIMEOUT: &str = "30s";

const LOCK_USER: &str = "SELECT pg_advisory_xact_lock($1)";
const READ_SNAPSHOT: &str = "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY";
const PING: &str = "SELECT 1";
const APPEND_EVENT: &str = "INSERT INTO outbox_events (user_id, payload) VALUES ($1, $2)";
const CLAIM_EVENTS: &str = "SELECT id, user_id, payload FROM outbox_events \
     ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED";
const REMOVE_EVENTS: &str = "DELETE FROM outbox_events WHERE id = ANY($1)";

const VERSION: &str = "SELECT version FROM versions WHERE user_id = $1";
const SET_VERSION: &str = "INSERT INTO versions (user_id, version) VALUES ($1, $2) \
     ON CONFLICT (user_id) DO UPDATE SET version = $2";

pub const STATEMENTS: &[&str] = &[
    LOCK_USER,
    READ_SNAPSHOT,
    PING,
    APPEND_EVENT,
    CLAIM_EVENTS,
    REMOVE_EVENTS,
    VERSION,
    SET_VERSION,
];

#[derive(Clone)]
pub struct Database {
    pool: PgPool,
    pub committed: Arc<Notify>,
}

pub type DatabaseTransaction = Transaction<'static, Postgres>;

impl Database {
    pub fn new(url: &str, connections_max: u32) -> Result<Self, Fault> {
        assert!(connections_max > 0);
        let options = PgConnectOptions::from_str(url)
            .map_err(Fault::internal_pure)?
            .options([
                ("lock_timeout", LOCK_TIMEOUT),
                ("statement_timeout", STATEMENT_TIMEOUT),
                (
                    "idle_in_transaction_session_timeout",
                    TRANSACTION_IDLE_TIMEOUT,
                ),
            ]);
        let pool = PgPoolOptions::new()
            .max_connections(connections_max)
            .min_connections(0)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .idle_timeout(IDLE_TIMEOUT)
            .max_lifetime(LIFETIME_MAX)
            .test_before_acquire(true)
            .connect_lazy_with(options);
        Ok(Self {
            pool,
            committed: Arc::new(Notify::new()),
        })
    }

    pub async fn migrate(&self, migrator: &sqlx::migrate::Migrator) -> Result<(), Fault> {
        migrator.run(&self.pool).await.map_err(Fault::internal_pure)
    }

    pub async fn ping(&self) -> bool {
        sqlx::query(PING).execute(&self.pool).await.is_ok()
    }

    pub async fn begin(&self) -> Result<DatabaseTransaction, Fault> {
        self.pool.begin().await.map_err(database_fault_pure)
    }

    pub async fn begin_write(&self, user_id: i32) -> Result<DatabaseTransaction, Fault> {
        assert!(user_id > 0);
        let mut transaction = self.begin().await?;
        lock(&mut transaction, i64::from(user_id)).await?;
        Ok(transaction)
    }

    pub async fn begin_read(&self) -> Result<DatabaseTransaction, Fault> {
        let mut transaction = self.begin().await?;
        sqlx::query(READ_SNAPSHOT)
            .execute(&mut *transaction)
            .await
            .map_err(database_fault_pure)?;
        Ok(transaction)
    }

    pub async fn commit(&self, transaction: DatabaseTransaction) -> Result<(), Fault> {
        transaction.commit().await.map_err(database_fault_pure)?;
        self.committed.notify_one();
        Ok(())
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

pub async fn lock(transaction: &mut DatabaseTransaction, key: i64) -> Result<(), Fault> {
    sqlx::query(LOCK_USER)
        .bind(key)
        .execute(&mut **transaction)
        .await
        .map_err(database_fault_pure)?;
    Ok(())
}

pub async fn append_event(
    transaction: &mut DatabaseTransaction,
    user_id: i32,
    payload: &str,
) -> Result<(), Fault> {
    assert!(user_id > 0);
    assert!(!payload.is_empty());
    sqlx::query(APPEND_EVENT)
        .bind(user_id)
        .bind(payload)
        .execute(&mut **transaction)
        .await
        .map_err(database_fault_pure)?;
    Ok(())
}

pub async fn version(transaction: &mut DatabaseTransaction, user_id: i32) -> Result<i32, Fault> {
    assert!(user_id > 0);
    let version: Option<i32> = sqlx::query_scalar(VERSION)
        .bind(user_id)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(database_fault_pure)?;
    Ok(version.unwrap_or(0))
}

pub async fn set_version(
    transaction: &mut DatabaseTransaction,
    user_id: i32,
    version: i32,
) -> Result<(), Fault> {
    assert!(user_id > 0);
    assert!(version > 0);
    sqlx::query(SET_VERSION)
        .bind(user_id)
        .bind(version)
        .execute(&mut **transaction)
        .await
        .map_err(database_fault_pure)?;
    Ok(())
}

pub fn database_fault_pure(error: sqlx::Error) -> Fault {
    let code = error.as_database_error().and_then(|cause| cause.code());
    match code.as_deref() {
        Some("40001" | "40P01" | "23505" | "23503" | "55P03") => Fault::Conflict,
        _ => Fault::internal_pure(error),
    }
}

struct PostgresClaim {
    transaction: DatabaseTransaction,
    events: Vec<OutboxEvent>,
}

#[async_trait]
impl OutboxStore for Database {
    async fn claim(&self, events_max: u32) -> Result<Box<dyn OutboxClaim>, Fault> {
        assert!(events_max > 0);
        let mut transaction = self.begin().await?;
        let rows = sqlx::query(CLAIM_EVENTS)
            .bind(i64::from(events_max))
            .fetch_all(&mut *transaction)
            .await
            .map_err(database_fault_pure)?;
        let events = rows
            .iter()
            .map(|row| {
                Ok(OutboxEvent {
                    id: row.try_get("id")?,
                    user_id: row.try_get("user_id")?,
                    payload: row.try_get("payload")?,
                })
            })
            .collect::<Result<Vec<OutboxEvent>, sqlx::Error>>()
            .map_err(database_fault_pure)?;
        Ok(Box::new(PostgresClaim {
            transaction,
            events,
        }))
    }
}

#[async_trait]
impl OutboxClaim for PostgresClaim {
    fn events(&self) -> &[OutboxEvent] {
        &self.events
    }

    async fn remove_published(mut self: Box<Self>) -> Result<(), Fault> {
        let ids: Vec<i64> = self.events.iter().map(|event| event.id).collect();
        assert!(!ids.is_empty());
        sqlx::query(REMOVE_EVENTS)
            .bind(&ids)
            .execute(&mut *self.transaction)
            .await
            .map_err(database_fault_pure)?;
        self.transaction.commit().await.map_err(database_fault_pure)
    }
}
