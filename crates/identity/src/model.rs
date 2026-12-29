use chrono::{DateTime, Utc};

#[derive(Clone, PartialEq, Eq)]
pub struct User {
    pub id: Option<i32>,
    pub email: String,
    pub email_key: String,
    pub password_hash: String,
    pub timezone: String,
    pub timezone_version: i64,
    pub accent_color: Option<String>,
    pub is_verified: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    Verification,
    Reset,
}

pub type TokenHash = [u8; 32];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StoredToken {
    pub user_id: i32,
    pub token_hash: TokenHash,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetRequest {
    pub email_key: String,
    pub requested_at: DateTime<Utc>,
    pub attempt_at: DateTime<Utc>,
    pub attempts: i32,
}
