use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use contracts::remote::Transfer;
use contracts::wire::{ListsData, RoutinesData, TodosData};
use foundation::fault::Fault;
use foundation::ports::{Clock, Entropy};
use foundation::text::is_blank_pure;
use foundation::timezones::{UserTimezone, parse_timezone_pure, today_pure};
use std::sync::Arc;
use tokio::sync::Semaphore;

use crate::emails::{reset_email_pure, verification_email_pure};
use crate::messages;
use crate::model::{ResetRequest, StoredToken, TokenKind, User};
use crate::ports::{
    IdentityStore, IdentityTransaction, Mailer, Passwords, Signer, TimezoneBroadcast,
};
use crate::rules::{
    TOKEN_BYTES, check_accent_color_pure, check_email_pure, check_password_pure,
    check_timezone_pure, email_key_pure, email_lock_pure, token_hash_pure, token_text_pure,
};

const VERIFICATION_LIFETIME: TimeDelta = TimeDelta::hours(24);
const RESET_LIFETIME: TimeDelta = TimeDelta::hours(1);
const RESET_RETRY_DELAY: TimeDelta = TimeDelta::seconds(30);
const RESET_ATTEMPTS_MAX: i32 = 5;
const RESET_QUEUE_LOCK: i64 = 0;
const SNAPSHOT_USERS_MAX: u32 = 1000;
const SNAPSHOT_PAGES_MAX: u32 = 1000;
pub const REGISTRATIONS_MAX: usize = 3;
const DEFAULT_TIMEZONE: &str = "UTC";

pub struct IdentityService {
    pub store: Arc<dyn IdentityStore>,
    pub clock: Arc<dyn Clock>,
    pub entropy: Arc<dyn Entropy>,
    pub mailer: Arc<dyn Mailer>,
    pub passwords: Arc<dyn Passwords>,
    pub signer: Arc<dyn Signer>,
    pub todos: Arc<dyn Transfer<TodosData>>,
    pub lists: Arc<dyn Transfer<ListsData>>,
    pub routines: Arc<dyn Transfer<RoutinesData>>,
    pub application_url: String,
    pub registrations: Semaphore,
}

pub struct Login {
    pub token: String,
    pub user: User,
}

fn user_timezone_pure(user_id: i32, user: &User) -> UserTimezone {
    assert!(user_id > 0);
    UserTimezone {
        user_id,
        timezone: user.timezone.clone(),
        version: user.timezone_version,
    }
}

fn new_user_pure(
    email: String,
    password_hash: String,
    timezone: String,
    now: DateTime<Utc>,
) -> User {
    User {
        id: None,
        email_key: email_key_pure(&email),
        email,
        password_hash,
        timezone,
        timezone_version: 1,
        accent_color: None,
        is_verified: false,
        created_at: now,
        updated_at: now,
    }
}

async fn existing_user(transaction: &mut dyn IdentityTransaction, id: i32) -> Result<User, Fault> {
    let user = transaction.user(id).await?;
    user.ok_or_else(|| Fault::rejected_pure(messages::USER_NOT_FOUND))
}

impl IdentityService {
    fn new_token(&self) -> String {
        let mut bytes = [0_u8; TOKEN_BYTES];
        self.entropy.fill(&mut bytes);
        token_text_pure(bytes)
    }

    pub async fn register(
        &self,
        email: String,
        password: String,
        timezone: Option<String>,
    ) -> Result<String, Fault> {
        check_email_pure(&email)?;
        if is_blank_pure(&password) {
            return Err(Fault::rejected_pure(messages::PASSWORD_REQUIRED));
        }
        let email_key = email_key_pure(&email);
        let existing = self
            .store
            .read()
            .await?
            .user_by_email(email_key.clone())
            .await?;
        if existing.is_some() {
            return Err(Fault::rejected_pure(messages::EMAIL_TAKEN));
        }
        check_password_pure(&password)?;
        let timezone = timezone.unwrap_or_else(|| DEFAULT_TIMEZONE.to_owned());
        check_timezone_pure(&timezone)?;
        let password_hash = self.passwords.hash(password).await?;
        let permit = self
            .registrations
            .acquire()
            .await
            .map_err(Fault::internal_pure)?;
        let mut transaction = self.store.write(email_lock_pure(&email_key)).await?;
        if transaction.user_by_email(email_key).await?.is_some() {
            return Err(Fault::rejected_pure(messages::EMAIL_TAKEN));
        }
        let now = self.clock.now();
        let user = new_user_pure(email.clone(), password_hash, timezone, now);
        let user_id = transaction.insert_user(user.clone()).await?;
        let token = self.new_token();
        let stored = StoredToken {
            user_id,
            token_hash: token_hash_pure(&token),
            expires_at: now + VERIFICATION_LIFETIME,
        };
        transaction
            .replace_token(TokenKind::Verification, stored)
            .await?;
        transaction
            .emit_timezone(user_timezone_pure(user_id, &user))
            .await?;
        let message = verification_email_pure(&self.application_url, email.clone(), &token);
        self.mailer.send(message).await?;
        transaction.commit().await?;
        drop(permit);
        Ok(email)
    }

    pub async fn login(&self, email: String, password: String) -> Result<Login, Fault> {
        check_email_pure(&email)?;
        if is_blank_pure(&password) {
            return Err(Fault::rejected_pure(messages::PASSWORD_REQUIRED));
        }
        let user = self
            .store
            .read()
            .await?
            .user_by_email(email_key_pure(&email))
            .await?;
        let password_hash = user.as_ref().map(|user| user.password_hash.clone());
        let is_correct = self.passwords.verify(password, password_hash).await?;
        let user = user.filter(|_| is_correct);
        let user = user.ok_or_else(|| Fault::rejected_pure(messages::CREDENTIALS_INVALID))?;
        if !user.is_verified {
            return Err(Fault::rejected_pure(messages::EMAIL_NOT_VERIFIED));
        }
        let user_id = user.id.expect("stored users have ids");
        Ok(Login {
            token: self.signer.sign(user_id, self.clock.now())?,
            user,
        })
    }

    pub async fn request_reset(&self, email: &str) -> Result<(), Fault> {
        check_email_pure(email)?;
        let email_key = email_key_pure(email);
        let now = self.clock.now();
        let mut transaction = self.store.write(email_lock_pure(&email_key)).await?;
        let request = ResetRequest {
            email_key,
            requested_at: now,
            attempt_at: now,
            attempts: 0,
        };
        transaction.request_reset(request).await?;
        transaction.commit().await
    }

    pub async fn process_reset(&self) -> Result<bool, Fault> {
        let now = self.clock.now();
        let mut transaction = self.store.write(RESET_QUEUE_LOCK).await?;
        let Some(request) = transaction
            .claim_reset(now, now + RESET_RETRY_DELAY)
            .await?
        else {
            return Ok(false);
        };
        transaction.commit().await?;
        assert!(request.attempts > 0);
        if request.attempts <= RESET_ATTEMPTS_MAX {
            self.send_reset(&request.email_key).await?;
        }
        let mut transaction = self.store.write(RESET_QUEUE_LOCK).await?;
        transaction.finish_reset(request).await?;
        transaction.commit().await?;
        Ok(true)
    }

    async fn send_reset(&self, email_key: &str) -> Result<(), Fault> {
        let user = self
            .store
            .read()
            .await?
            .user_by_email(email_key.to_owned())
            .await?;
        let Some(user) = user else {
            return Ok(());
        };
        let user_id = user.id.expect("stored users have ids");
        let token = self.new_token();
        let stored = StoredToken {
            user_id,
            token_hash: token_hash_pure(&token),
            expires_at: self.clock.now() + RESET_LIFETIME,
        };
        let mut transaction = self.store.write(i64::from(user_id)).await?;
        transaction.replace_token(TokenKind::Reset, stored).await?;
        transaction.commit().await?;
        self.mailer
            .send(reset_email_pure(&self.application_url, user.email, &token))
            .await
    }

    pub async fn reset_password(&self, token: &str, password: String) -> Result<(), Fault> {
        if is_blank_pure(token) {
            return Err(Fault::rejected_pure(messages::TOKEN_REQUIRED));
        }
        if is_blank_pure(&password) {
            return Err(Fault::rejected_pure(messages::NEW_PASSWORD_REQUIRED));
        }
        let token_hash = token_hash_pure(token);
        let stored = self
            .store
            .read()
            .await?
            .token(TokenKind::Reset, token_hash)
            .await?;
        let stored = stored.ok_or_else(|| Fault::rejected_pure(messages::RESET_TOKEN_INVALID))?;
        if stored.expires_at < self.clock.now() {
            return Err(Fault::rejected_pure(messages::RESET_TOKEN_EXPIRED));
        }
        check_password_pure(&password)?;
        let password_hash = self.passwords.hash(password).await?;
        let mut transaction = self.store.write(i64::from(stored.user_id)).await?;
        if transaction
            .token(TokenKind::Reset, token_hash)
            .await?
            .is_none()
        {
            return Err(Fault::rejected_pure(messages::RESET_TOKEN_INVALID));
        }
        let user = existing_user(transaction.as_mut(), stored.user_id).await?;
        let user = User {
            password_hash,
            updated_at: self.clock.now(),
            ..user
        };
        transaction.update_user(user).await?;
        transaction
            .delete_token(TokenKind::Reset, stored.user_id)
            .await?;
        transaction.commit().await
    }

    pub async fn verify_email(&self, token: &str) -> Result<(), Fault> {
        if is_blank_pure(token) {
            return Err(Fault::rejected_pure(messages::TOKEN_REQUIRED));
        }
        let kind = TokenKind::Verification;
        let token_hash = token_hash_pure(token);
        let invalid = || Fault::rejected_pure(messages::VERIFICATION_TOKEN_INVALID);
        let stored = self.store.read().await?.token(kind, token_hash).await?;
        let stored = stored.ok_or_else(invalid)?;
        if stored.expires_at < self.clock.now() {
            return Err(Fault::rejected_pure(messages::VERIFICATION_TOKEN_EXPIRED));
        }
        let mut transaction = self.store.write(i64::from(stored.user_id)).await?;
        if transaction.token(kind, token_hash).await?.is_none() {
            return Err(invalid());
        }
        let user = existing_user(transaction.as_mut(), stored.user_id).await?;
        if user.is_verified {
            return Err(Fault::rejected_pure(messages::EMAIL_ALREADY_VERIFIED));
        }
        let user = User {
            is_verified: true,
            updated_at: self.clock.now(),
            ..user
        };
        transaction.update_user(user).await?;
        transaction.delete_token(kind, stored.user_id).await?;
        transaction.commit().await
    }

    pub async fn user(&self, user_id: i32) -> Result<User, Fault> {
        let mut transaction = self.store.read().await?;
        existing_user(transaction.as_mut(), user_id).await
    }

    pub async fn timezone(&self, user_id: i32) -> Result<UserTimezone, Fault> {
        Ok(user_timezone_pure(user_id, &self.user(user_id).await?))
    }

    pub async fn today(&self, user_id: i32) -> Result<NaiveDate, Fault> {
        let user = self.user(user_id).await?;
        let timezone = parse_timezone_pure(&user.timezone).expect("stored timezones are valid");
        Ok(today_pure(self.clock.now(), timezone))
    }

    pub async fn update_timezone(&self, user_id: i32, timezone: String) -> Result<User, Fault> {
        check_timezone_pure(&timezone)?;
        let mut transaction = self.store.write(i64::from(user_id)).await?;
        let user = existing_user(transaction.as_mut(), user_id).await?;
        let user = User {
            timezone,
            timezone_version: user.timezone_version + 1,
            updated_at: self.clock.now(),
            ..user
        };
        transaction.update_user(user.clone()).await?;
        transaction
            .emit_timezone(user_timezone_pure(user_id, &user))
            .await?;
        transaction.commit().await?;
        Ok(user)
    }

    pub async fn update_accent_color(
        &self,
        user_id: i32,
        accent_color: Option<String>,
    ) -> Result<User, Fault> {
        accent_color
            .as_deref()
            .map_or(Ok(()), check_accent_color_pure)?;
        let mut transaction = self.store.write(i64::from(user_id)).await?;
        let user = existing_user(transaction.as_mut(), user_id).await?;
        let user = User {
            accent_color,
            updated_at: self.clock.now(),
            ..user
        };
        transaction.update_user(user.clone()).await?;
        transaction.commit().await?;
        Ok(user)
    }

    pub async fn broadcast_timezones(
        &self,
        broadcast: &dyn TimezoneBroadcast,
    ) -> Result<(), Fault> {
        let mut last_id = 0;
        for _ in 0..SNAPSHOT_PAGES_MAX {
            let mut transaction = self.store.read().await?;
            let page = transaction
                .timezones_after(last_id, SNAPSHOT_USERS_MAX)
                .await?;
            drop(transaction);
            let Some(last) = page.last() else {
                break;
            };
            assert!(last.user_id > last_id);
            last_id = last.user_id;
            broadcast.send(&page).await?;
        }
        Ok(())
    }
}
