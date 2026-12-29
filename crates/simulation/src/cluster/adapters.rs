use async_trait::async_trait;
use chrono::{DateTime, Utc};
use contracts::remote::Transfer;
use contracts::wire::{ListsData, RoutinesData, TodosData};
use foundation::fault::Fault;
use foundation::timezones::{TimezoneSource, UserTimezone};
use identity::emails::Email;
use identity::ports::{Mailer, Passwords, Signer};
use std::sync::{Arc, Mutex};

use crate::cluster::Instances;
use crate::engine::world::{World, lost_pure};
use crate::models::account::hashed_pure;

#[derive(Clone, Debug)]
pub struct Mail {
    pub to: String,
    pub token: String,
    pub is_reset: bool,
}

pub struct SimulatedMailer {
    pub world: Arc<World>,
    pub mails: Mutex<Vec<Mail>>,
}

impl SimulatedMailer {
    pub fn mails_to(&self, email_key: &str) -> Vec<Mail> {
        let mails = self.mails.lock().expect("a panic ends the process");
        mails
            .iter()
            .filter(|mail| mail.to.to_lowercase() == email_key)
            .cloned()
            .collect()
    }
}

fn mail_pure(email: &Email) -> Mail {
    let (_, rest) = email
        .html
        .split_once("?token=")
        .expect("emails carry a link");
    let token = rest
        .split(|letter: char| !letter.is_ascii_hexdigit())
        .next();
    let token = token.expect("links end with a token").to_owned();
    assert!(token.len() == 64);
    let is_reset = email.html.contains("/reset-password?token=");
    Mail {
        to: email.to.clone(),
        token,
        is_reset,
    }
}

#[async_trait]
impl Mailer for SimulatedMailer {
    async fn send(&self, email: Email) -> Result<(), Fault> {
        self.world.pause().await;
        if self
            .world
            .fails("email refused", |rates| rates.email_failed)
        {
            return Err(lost_pure("the email was refused"));
        }
        self.mails
            .lock()
            .expect("a panic ends the process")
            .push(mail_pure(&email));
        self.world.pause().await;
        if self
            .world
            .fails("email reply lost", |rates| rates.reply_lost)
        {
            return Err(lost_pure("the email reply was lost"));
        }
        Ok(())
    }
}

pub struct SimulatedPasswords {
    pub world: Arc<World>,
}

#[async_trait]
impl Passwords for SimulatedPasswords {
    async fn hash(&self, password: String) -> Result<String, Fault> {
        self.world.pause().await;
        Ok(hashed_pure(&password))
    }

    async fn verify(&self, password: String, password_hash: Option<String>) -> Result<bool, Fault> {
        self.world.pause().await;
        Ok(password_hash.is_some_and(|password_hash| password_hash == hashed_pure(&password)))
    }
}

pub struct SimulatedSigner;

pub fn signed_pure(user_id: i32) -> String {
    format!("signed for {user_id}")
}

impl Signer for SimulatedSigner {
    fn sign(&self, user_id: i32, _now: DateTime<Utc>) -> Result<String, Fault> {
        Ok(signed_pure(user_id))
    }
}

pub struct RemoteService {
    pub world: Arc<World>,
    pub instances: Arc<Instances>,
}

#[async_trait]
impl TimezoneSource for RemoteService {
    async fn timezone(&self, user_id: i32) -> Result<UserTimezone, Fault> {
        self.world.count("timezone fetched");
        let slots = &self.instances.identity;
        let work = |instance: Arc<identity::service::IdentityService>| async move {
            instance.timezone(user_id).await
        };
        slots.call(&self.world, work).await
    }
}

macro_rules! remote_transfer {
    ($records:ident, $slot:ident) => {
        #[async_trait]
        impl Transfer<$records> for RemoteService {
            async fn export(&self, user_id: i32) -> Result<$records, Fault> {
                let work = |instance: Arc<crate::cluster::$slot::Running>| async move {
                    instance.service.export(user_id).await
                };
                self.instances.$slot.call(&self.world, work).await
            }

            async fn import(&self, records: $records) -> Result<(), Fault> {
                let work = |instance: Arc<crate::cluster::$slot::Running>| async move {
                    instance.service.import(records).await
                };
                self.instances.$slot.call(&self.world, work).await
            }
        }
    };
}

remote_transfer!(TodosData, todos);
remote_transfer!(ListsData, lists);
remote_transfer!(RoutinesData, routines);
