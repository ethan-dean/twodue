use async_trait::async_trait;
use chrono::{DateTime, Utc};
use foundation::fault::Fault;
use foundation::postgres::{
    Database, DatabaseTransaction, append_events, database_fault_pure as fault_pure, lock,
};
use foundation::timezones::UserTimezone;
use sqlx::Row;
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;

use crate::model::{ResetRequest, StoredToken, TokenHash, TokenKind, User};
use crate::ports::{IdentityStore, IdentityTransaction};

const USER: &str = "SELECT * FROM users WHERE id = $1";
const USER_BY_EMAIL: &str = "SELECT * FROM users WHERE email_key = $1";
const INSERT_USER: &str = "INSERT INTO users (email, email_key, password_hash, timezone, \
     timezone_version, accent_color, is_verified, created_at, updated_at) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id";
const UPDATE_USER: &str = "UPDATE users SET password_hash = $2, timezone = $3, \
     timezone_version = $4, accent_color = $5, is_verified = $6, updated_at = $7 WHERE id = $1";
const VERIFICATION_TOKEN: &str = "SELECT * FROM verification_tokens WHERE token_hash = $1";
const REPLACE_VERIFICATION_TOKEN: &str = "INSERT INTO verification_tokens \
     (user_id, token_hash, expires_at) VALUES ($1, $2, $3) \
     ON CONFLICT (user_id) DO UPDATE SET token_hash = $2, expires_at = $3";
const DELETE_VERIFICATION_TOKEN: &str = "DELETE FROM verification_tokens WHERE user_id = $1";
const RESET_TOKEN: &str = "SELECT * FROM reset_tokens WHERE token_hash = $1";
const REPLACE_RESET_TOKEN: &str = "INSERT INTO reset_tokens (user_id, token_hash, expires_at) \
     VALUES ($1, $2, $3) ON CONFLICT (user_id) DO UPDATE SET token_hash = $2, expires_at = $3";
const DELETE_RESET_TOKEN: &str = "DELETE FROM reset_tokens WHERE user_id = $1";
const REQUEST_RESET: &str = "INSERT INTO reset_requests \
     (email_key, requested_at, attempt_at, attempts) VALUES ($1, $2, $3, $4) \
     ON CONFLICT (email_key) DO UPDATE SET requested_at = $2, attempt_at = $3, attempts = $4";
const CLAIM_RESET: &str = "UPDATE reset_requests SET attempts = attempts + 1, attempt_at = $2 \
     WHERE email_key = (SELECT email_key FROM reset_requests WHERE attempt_at <= $1 \
     ORDER BY attempt_at, email_key LIMIT 1) RETURNING *";
const FINISH_RESET: &str =
    "DELETE FROM reset_requests WHERE email_key = $1 AND requested_at = $2 AND attempts = $3";
const TIMEZONES_AFTER: &str = "SELECT id, timezone, timezone_version FROM users WHERE id > $1 \
     ORDER BY id LIMIT $2";

pub const STATEMENTS: &[&str] = &[
    USER,
    USER_BY_EMAIL,
    INSERT_USER,
    UPDATE_USER,
    VERIFICATION_TOKEN,
    REPLACE_VERIFICATION_TOKEN,
    DELETE_VERIFICATION_TOKEN,
    RESET_TOKEN,
    REPLACE_RESET_TOKEN,
    DELETE_RESET_TOKEN,
    REQUEST_RESET,
    CLAIM_RESET,
    FINISH_RESET,
    TIMEZONES_AFTER,
];

pub struct PostgresIdentity {
    pub database: Database,
}

struct PostgresTransaction {
    database: Database,
    transaction: DatabaseTransaction,
}

type Prepared = Query<'static, sqlx::Postgres, PgArguments>;

fn user_pure(row: &PgRow) -> Result<User, sqlx::Error> {
    Ok(User {
        id: Some(row.try_get("id")?),
        email: row.try_get("email")?,
        email_key: row.try_get("email_key")?,
        password_hash: row.try_get("password_hash")?,
        timezone: row.try_get("timezone")?,
        timezone_version: row.try_get("timezone_version")?,
        accent_color: row.try_get("accent_color")?,
        is_verified: row.try_get("is_verified")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn token_pure(row: &PgRow) -> Result<StoredToken, sqlx::Error> {
    let bytes: Vec<u8> = row.try_get("token_hash")?;
    Ok(StoredToken {
        user_id: row.try_get("user_id")?,
        token_hash: bytes.try_into().expect("stored hashes have 32 bytes"),
        expires_at: row.try_get("expires_at")?,
    })
}

fn reset_request_pure(row: &PgRow) -> Result<ResetRequest, sqlx::Error> {
    Ok(ResetRequest {
        email_key: row.try_get("email_key")?,
        requested_at: row.try_get("requested_at")?,
        attempt_at: row.try_get("attempt_at")?,
        attempts: row.try_get("attempts")?,
    })
}

fn timezone_pure(row: &PgRow) -> Result<UserTimezone, sqlx::Error> {
    Ok(UserTimezone {
        user_id: row.try_get("id")?,
        timezone: row.try_get("timezone")?,
        version: row.try_get("timezone_version")?,
    })
}

impl PostgresTransaction {
    async fn rows<Record>(
        &mut self,
        query: Prepared,
        read: fn(&PgRow) -> Result<Record, sqlx::Error>,
    ) -> Result<Vec<Record>, Fault> {
        let rows = query
            .fetch_all(&mut *self.transaction)
            .await
            .map_err(fault_pure)?;
        rows.iter()
            .map(read)
            .collect::<Result<Vec<Record>, _>>()
            .map_err(fault_pure)
    }

    async fn run(&mut self, query: Prepared) -> Result<(), Fault> {
        query
            .execute(&mut *self.transaction)
            .await
            .map_err(fault_pure)?;
        Ok(())
    }
}

#[async_trait]
impl IdentityStore for PostgresIdentity {
    async fn write(&self, key: i64) -> Result<Box<dyn IdentityTransaction>, Fault> {
        let mut transaction = self.database.begin().await?;
        lock(&mut transaction, key).await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
        }))
    }

    async fn read(&self) -> Result<Box<dyn IdentityTransaction>, Fault> {
        let transaction = self.database.begin_read().await?;
        Ok(Box::new(PostgresTransaction {
            database: self.database.clone(),
            transaction,
        }))
    }
}

#[async_trait]
impl IdentityTransaction for PostgresTransaction {
    async fn user(&mut self, id: i32) -> Result<Option<User>, Fault> {
        Ok(self
            .rows(sqlx::query(USER).bind(id), user_pure)
            .await?
            .pop())
    }

    async fn user_by_email(&mut self, email_key: String) -> Result<Option<User>, Fault> {
        Ok(self
            .rows(sqlx::query(USER_BY_EMAIL).bind(email_key), user_pure)
            .await?
            .pop())
    }

    async fn insert_user(&mut self, user: User) -> Result<i32, Fault> {
        assert!(user.id.is_none());
        let query = sqlx::query(INSERT_USER)
            .bind(user.email)
            .bind(user.email_key)
            .bind(user.password_hash)
            .bind(user.timezone)
            .bind(user.timezone_version)
            .bind(user.accent_color)
            .bind(user.is_verified)
            .bind(user.created_at)
            .bind(user.updated_at);
        let id = self.rows(query, |row| row.try_get("id")).await?.pop();
        Ok(id.expect("an insert returns its id"))
    }

    async fn update_user(&mut self, user: User) -> Result<(), Fault> {
        assert!(user.id.is_some());
        let query = sqlx::query(UPDATE_USER)
            .bind(user.id)
            .bind(user.password_hash)
            .bind(user.timezone)
            .bind(user.timezone_version)
            .bind(user.accent_color)
            .bind(user.is_verified)
            .bind(user.updated_at);
        self.run(query).await
    }

    async fn token(
        &mut self,
        kind: TokenKind,
        token_hash: TokenHash,
    ) -> Result<Option<StoredToken>, Fault> {
        let statement = match kind {
            TokenKind::Verification => VERIFICATION_TOKEN,
            TokenKind::Reset => RESET_TOKEN,
        };
        let query = sqlx::query(statement).bind(token_hash.to_vec());
        Ok(self.rows(query, token_pure).await?.pop())
    }

    async fn replace_token(&mut self, kind: TokenKind, token: StoredToken) -> Result<(), Fault> {
        let statement = match kind {
            TokenKind::Verification => REPLACE_VERIFICATION_TOKEN,
            TokenKind::Reset => REPLACE_RESET_TOKEN,
        };
        let query = sqlx::query(statement)
            .bind(token.user_id)
            .bind(token.token_hash.to_vec())
            .bind(token.expires_at);
        self.run(query).await
    }

    async fn delete_token(&mut self, kind: TokenKind, user_id: i32) -> Result<(), Fault> {
        let statement = match kind {
            TokenKind::Verification => DELETE_VERIFICATION_TOKEN,
            TokenKind::Reset => DELETE_RESET_TOKEN,
        };
        self.run(sqlx::query(statement).bind(user_id)).await
    }

    async fn request_reset(&mut self, request: ResetRequest) -> Result<(), Fault> {
        let query = sqlx::query(REQUEST_RESET)
            .bind(request.email_key)
            .bind(request.requested_at)
            .bind(request.attempt_at)
            .bind(request.attempts);
        self.run(query).await
    }

    async fn claim_reset(
        &mut self,
        now: DateTime<Utc>,
        attempt_at: DateTime<Utc>,
    ) -> Result<Option<ResetRequest>, Fault> {
        assert!(attempt_at > now);
        let query = sqlx::query(CLAIM_RESET).bind(now).bind(attempt_at);
        Ok(self.rows(query, reset_request_pure).await?.pop())
    }

    async fn finish_reset(&mut self, request: ResetRequest) -> Result<(), Fault> {
        let query = sqlx::query(FINISH_RESET)
            .bind(request.email_key)
            .bind(request.requested_at)
            .bind(request.attempts);
        self.run(query).await
    }

    async fn timezones_after(&mut self, id: i32, count: u32) -> Result<Vec<UserTimezone>, Fault> {
        let query = sqlx::query(TIMEZONES_AFTER).bind(id).bind(i64::from(count));
        self.rows(query, timezone_pure).await
    }

    async fn emit_timezone(&mut self, timezone: UserTimezone) -> Result<(), Fault> {
        let user_id = timezone.user_id;
        let payload = serde_json::to_string(&[timezone]).map_err(Fault::internal_pure)?;
        append_events(&mut self.transaction, user_id, &[payload]).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.database.commit(self.transaction).await
    }
}
