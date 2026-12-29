use async_trait::async_trait;
use chrono::{DateTime, Utc};
use foundation::fault::Fault;
use foundation::timezones::UserTimezone;
use identity::model::{ResetRequest, StoredToken, TokenHash, TokenKind, User};
use identity::ports::{IdentityStore, IdentityTransaction};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::engine::database::{SimulatedDatabase, SimulatedTransaction, Tables};

#[derive(Clone, Default)]
pub struct IdentityTables {
    pub users: BTreeMap<i32, User>,
    pub tokens: BTreeMap<(TokenKind, i32), StoredToken>,
    pub requests: BTreeMap<String, ResetRequest>,
}

impl Tables for IdentityTables {
    fn check(&self) {
        let mut emails = BTreeSet::new();
        assert!(
            self.users
                .values()
                .all(|user| emails.insert(&user.email_key))
        );
        assert!(self.users.values().all(|user| user.timezone_version > 0));
        assert!(
            self.tokens
                .keys()
                .all(|(_, user_id)| self.users.contains_key(user_id))
        );
    }
}

impl IdentityTables {
    pub fn user_by_email(&self, email_key: &str) -> Option<&User> {
        self.users.values().find(|user| user.email_key == email_key)
    }
}

pub struct SimulatedIdentity(pub Arc<SimulatedDatabase<IdentityTables>>);

#[async_trait]
impl IdentityStore for SimulatedIdentity {
    async fn write(&self, lock: i64) -> Result<Box<dyn IdentityTransaction>, Fault> {
        Ok(Box::new(self.0.begin(Some(lock)).await?))
    }

    async fn read(&self) -> Result<Box<dyn IdentityTransaction>, Fault> {
        Ok(Box::new(self.0.begin(None).await?))
    }
}

#[async_trait]
impl IdentityTransaction for SimulatedTransaction<IdentityTables> {
    async fn user(&mut self, id: i32) -> Result<Option<User>, Fault> {
        SimulatedTransaction::read(self, |tables| tables.users.get(&id).cloned()).await
    }

    async fn user_by_email(&mut self, email_key: String) -> Result<Option<User>, Fault> {
        let query = |tables: &IdentityTables| tables.user_by_email(&email_key).cloned();
        SimulatedTransaction::read(self, query).await
    }

    async fn insert_user(&mut self, user: User) -> Result<i32, Fault> {
        assert!(self.key() < 0);
        let id = self.next_ids(1)[0];
        let user = User {
            id: Some(id),
            ..user
        };
        let change = move |tables: &mut IdentityTables| {
            tables.users.insert(id, user.clone());
        };
        self.write(change).await?;
        Ok(id)
    }

    async fn update_user(&mut self, user: User) -> Result<(), Fault> {
        let id = user.id.expect("stored users have ids");
        assert!(self.key() == i64::from(id));
        let change = move |tables: &mut IdentityTables| {
            tables.users.insert(id, user.clone()).expect("it exists");
        };
        self.write(change).await
    }

    async fn token(
        &mut self,
        kind: TokenKind,
        token_hash: TokenHash,
    ) -> Result<Option<StoredToken>, Fault> {
        let query = |tables: &IdentityTables| {
            let mut tokens = tables
                .tokens
                .iter()
                .filter(|((stored, _), _)| *stored == kind);
            tokens
                .find(|(_, token)| token.token_hash == token_hash)
                .map(|(_, token)| *token)
        };
        SimulatedTransaction::read(self, query).await
    }

    async fn replace_token(&mut self, kind: TokenKind, token: StoredToken) -> Result<(), Fault> {
        let change = move |tables: &mut IdentityTables| {
            tables.tokens.insert((kind, token.user_id), token);
        };
        self.write(change).await
    }

    async fn delete_token(&mut self, kind: TokenKind, user_id: i32) -> Result<(), Fault> {
        assert!(self.key() == i64::from(user_id));
        let change = move |tables: &mut IdentityTables| {
            tables.tokens.remove(&(kind, user_id));
        };
        self.write(change).await
    }

    async fn request_reset(&mut self, request: ResetRequest) -> Result<(), Fault> {
        let change = move |tables: &mut IdentityTables| {
            tables
                .requests
                .insert(request.email_key.clone(), request.clone());
        };
        self.write(change).await
    }

    async fn claim_reset(
        &mut self,
        now: DateTime<Utc>,
        attempt_at: DateTime<Utc>,
    ) -> Result<Option<ResetRequest>, Fault> {
        let query = |tables: &IdentityTables| {
            let due = tables
                .requests
                .values()
                .filter(|request| request.attempt_at <= now);
            due.min_by_key(|request| request.attempt_at).cloned()
        };
        let Some(request) = SimulatedTransaction::read(self, query).await? else {
            return Ok(None);
        };
        let request = ResetRequest {
            attempts: request.attempts + 1,
            attempt_at,
            ..request
        };
        let email_key = request.email_key.clone();
        let change = move |tables: &mut IdentityTables| {
            if let Some(stored) = tables.requests.get_mut(&email_key) {
                stored.attempts += 1;
                stored.attempt_at = attempt_at;
            }
        };
        self.write(change).await?;
        Ok(Some(request))
    }

    async fn finish_reset(&mut self, request: ResetRequest) -> Result<(), Fault> {
        let change = move |tables: &mut IdentityTables| {
            let is_same = tables
                .requests
                .get(&request.email_key)
                .is_some_and(|stored| {
                    stored.requested_at == request.requested_at
                        && stored.attempts == request.attempts
                });
            if is_same {
                tables.requests.remove(&request.email_key);
            }
        };
        self.write(change).await
    }

    async fn timezones_after(&mut self, id: i32, count: u32) -> Result<Vec<UserTimezone>, Fault> {
        let count = usize::try_from(count).expect("limit fits in usize");
        let query = |tables: &IdentityTables| {
            let users = tables.users.range(id + 1..).take(count);
            let timezones = users.map(|(id, user)| UserTimezone {
                user_id: *id,
                timezone: user.timezone.clone(),
                version: user.timezone_version,
            });
            timezones.collect()
        };
        SimulatedTransaction::read(self, query).await
    }

    async fn emit_timezone(&mut self, timezone: UserTimezone) -> Result<(), Fault> {
        let payload = serde_json::to_string(&[&timezone]).expect("timezones serialize");
        self.append(timezone.user_id, payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        SimulatedTransaction::commit(*self).await
    }
}
