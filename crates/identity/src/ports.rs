use async_trait::async_trait;
use chrono::{DateTime, Utc};
use foundation::fault::Fault;
use foundation::timezones::UserTimezone;

use crate::emails::Email;
use crate::model::{ResetRequest, StoredToken, TokenHash, TokenKind, User};

#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, email: Email) -> Result<(), Fault>;
}

#[async_trait]
pub trait Passwords: Send + Sync {
    async fn hash(&self, password: String) -> Result<String, Fault>;
    async fn verify(&self, password: String, password_hash: Option<String>) -> Result<bool, Fault>;
}

pub trait Signer: Send + Sync {
    fn sign(&self, user_id: i32, now: DateTime<Utc>) -> Result<String, Fault>;
}

#[async_trait]
pub trait TimezoneBroadcast: Send + Sync {
    async fn send(&self, timezones: &[UserTimezone]) -> Result<(), Fault>;
}

#[async_trait]
pub trait IdentityStore: Send + Sync {
    async fn write(&self, lock: i64) -> Result<Box<dyn IdentityTransaction>, Fault>;
    async fn read(&self) -> Result<Box<dyn IdentityTransaction>, Fault>;
}

#[async_trait]
pub trait IdentityTransaction: Send {
    async fn user(&mut self, id: i32) -> Result<Option<User>, Fault>;
    async fn user_by_email(&mut self, email_key: String) -> Result<Option<User>, Fault>;
    async fn insert_user(&mut self, user: User) -> Result<i32, Fault>;
    async fn update_user(&mut self, user: User) -> Result<(), Fault>;
    async fn token(
        &mut self,
        kind: TokenKind,
        token_hash: TokenHash,
    ) -> Result<Option<StoredToken>, Fault>;
    async fn replace_token(&mut self, kind: TokenKind, token: StoredToken) -> Result<(), Fault>;
    async fn delete_token(&mut self, kind: TokenKind, user_id: i32) -> Result<(), Fault>;
    async fn request_reset(&mut self, request: ResetRequest) -> Result<(), Fault>;
    async fn claim_reset(
        &mut self,
        now: DateTime<Utc>,
        attempt_at: DateTime<Utc>,
    ) -> Result<Option<ResetRequest>, Fault>;
    async fn finish_reset(&mut self, request: ResetRequest) -> Result<(), Fault>;
    async fn timezones_after(&mut self, id: i32, count: u32) -> Result<Vec<UserTimezone>, Fault>;
    async fn emit_timezone(&mut self, timezone: UserTimezone) -> Result<(), Fault>;
    async fn commit(self: Box<Self>) -> Result<(), Fault>;
}
