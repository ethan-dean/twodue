#![allow(clippy::disallowed_methods)]

use argon2::password_hash::phc::PasswordHash;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};
use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use foundation::fault::Fault;
use foundation::nats::Broadcast;
use foundation::ports::Entropy;
use foundation::real::SystemEntropy;
use foundation::timezones::UserTimezone;
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm as TokenAlgorithm, EncodingKey, Header, encode};
use serde::Serialize;
use std::time::Duration;
use tokio::sync::Semaphore;

use crate::emails::Email;
use crate::messages;
use crate::ports::{Mailer, Passwords, Signer, TimezoneBroadcast};

const HASHES_MAX: usize = 4;
const HASH_MEMORY_KIBIBYTES: u32 = 19 * 1024;
const HASH_ITERATIONS: u32 = 2;
const HASH_LANES: u32 = 1;
const SALT_BYTES: usize = 16;
const EMAIL_TIMEOUT: Duration = Duration::from_secs(8);
const TOKEN_LIFETIME: TimeDelta = TimeDelta::days(7);
const KEY_ID: &str = "identity";

fn argon2_pure() -> Argon2<'static> {
    let params = Params::new(HASH_MEMORY_KIBIBYTES, HASH_ITERATIONS, HASH_LANES, None);
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        params.expect("the parameters are valid"),
    )
}

fn hash_pure(password: &str, salt: &[u8]) -> Result<String, Fault> {
    let hash: PasswordHash = argon2_pure()
        .hash_password_with_salt(password.as_bytes(), salt)
        .map_err(Fault::internal_pure)?;
    Ok(hash.to_string())
}

fn verify_pure(password: &str, password_hash: &str) -> Result<bool, Fault> {
    let parsed = PasswordHash::new(password_hash).map_err(Fault::internal_pure)?;
    Ok(argon2_pure()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

pub struct Argon2Passwords {
    permits: Semaphore,
    absent_hash: String,
}

impl Argon2Passwords {
    pub fn new() -> Result<Self, Fault> {
        let mut secret = [0_u8; 64];
        SystemEntropy.fill(&mut secret);
        let (password, salt) = secret.split_at(48);
        let absent_hash = hash_pure(&format!("{password:?}"), salt)?;
        Ok(Self {
            permits: Semaphore::new(HASHES_MAX),
            absent_hash,
        })
    }
}

#[async_trait]
impl Passwords for Argon2Passwords {
    async fn hash(&self, password: String) -> Result<String, Fault> {
        let _permit = self.permits.acquire().await.map_err(Fault::internal_pure)?;
        let mut salt = [0_u8; SALT_BYTES];
        SystemEntropy.fill(&mut salt);
        let work = tokio::task::spawn_blocking(move || hash_pure(&password, &salt));
        work.await.map_err(Fault::internal_pure)?
    }

    async fn verify(&self, password: String, password_hash: Option<String>) -> Result<bool, Fault> {
        let _permit = self.permits.acquire().await.map_err(Fault::internal_pure)?;
        let is_present = password_hash.is_some();
        let password_hash = password_hash.unwrap_or_else(|| self.absent_hash.clone());
        let work = tokio::task::spawn_blocking(move || verify_pure(&password, &password_hash));
        Ok(work.await.map_err(Fault::internal_pure)?? && is_present)
    }
}

#[derive(Serialize)]
struct Claims {
    sub: String,
    iat: i64,
    exp: i64,
}

pub struct RsaSigner {
    key: EncodingKey,
}

impl RsaSigner {
    pub fn from_file(path: &str) -> Result<Self, Fault> {
        let pem = std::fs::read(path).map_err(|error| {
            Fault::internal_pure(format!("the signing key is unreadable: {error}"))
        })?;
        let key = EncodingKey::from_rsa_pem(&pem)
            .map_err(|_| Fault::internal_pure("the signing key is not an RSA private key"))?;
        Ok(Self { key })
    }

    pub fn public_keys_pure(&self) -> Result<String, Fault> {
        let mut key = Jwk::from_encoding_key(&self.key, TokenAlgorithm::RS256)
            .map_err(Fault::internal_pure)?;
        key.common.key_id = Some(KEY_ID.to_owned());
        serde_json::to_string(&JwkSet { keys: vec![key] }).map_err(Fault::internal_pure)
    }
}

impl Signer for RsaSigner {
    fn sign(&self, user_id: i32, now: DateTime<Utc>) -> Result<String, Fault> {
        assert!(user_id > 0);
        let header = Header {
            kid: Some(KEY_ID.to_owned()),
            ..Header::new(TokenAlgorithm::RS256)
        };
        let claims = Claims {
            sub: user_id.to_string(),
            iat: now.timestamp(),
            exp: (now + TOKEN_LIFETIME).timestamp(),
        };
        encode(&header, &claims, &self.key).map_err(Fault::internal_pure)
    }
}

#[derive(Serialize)]
struct ResendEmail<'email> {
    from: &'email str,
    to: [&'email str; 1],
    subject: &'email str,
    html: &'email str,
}

pub struct ResendMailer {
    client: reqwest::Client,
    url: String,
    key: String,
    from: String,
}

impl ResendMailer {
    pub fn new(url: &str, key: String, from: String) -> Result<Self, Fault> {
        let client = reqwest::Client::builder()
            .timeout(EMAIL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(Fault::internal_pure)?;
        Ok(Self {
            client,
            url: format!("{url}/emails"),
            key,
            from,
        })
    }
}

#[async_trait]
impl Mailer for ResendMailer {
    async fn send(&self, email: Email) -> Result<(), Fault> {
        let body = ResendEmail {
            from: &self.from,
            to: [&email.to],
            subject: email.subject,
            html: &email.html,
        };
        let request = self
            .client
            .post(&self.url)
            .bearer_auth(&self.key)
            .json(&body);
        match request.send().await.map(|response| response.status()) {
            Ok(status) if status.is_success() => Ok(()),
            Ok(status) if matches!(status.as_u16(), 400 | 422) => {
                Err(Fault::rejected_pure(messages::EMAIL_REJECTED))
            }
            Ok(status) => {
                tracing::debug!(%status, "the email service refused a request");
                Err(Fault::rejected_pure(messages::EMAIL_UNAVAILABLE))
            }
            Err(error) => {
                let error = error.without_url();
                tracing::debug!(%error, "the email service could not be reached");
                Err(Fault::rejected_pure(messages::EMAIL_UNAVAILABLE))
            }
        }
    }
}

#[async_trait]
impl TimezoneBroadcast for Broadcast {
    async fn send(&self, timezones: &[UserTimezone]) -> Result<(), Fault> {
        let payload = serde_json::to_string(timezones).map_err(Fault::internal_pure)?;
        Broadcast::send(self, payload).await
    }
}
