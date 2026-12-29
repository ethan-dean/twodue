use chrono::{DateTime, TimeDelta, Utc};
use identity::model::{TokenHash, TokenKind};
use identity::rules::token_hash_pure;

use crate::models::kit::{Id, When, matches_exactly, matches_fields};
use crate::stores::identity::IdentityTables;

matches_exactly!(DateTime<Utc>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Secret {
    Known(TokenHash, DateTime<Utc>),
    New,
}

impl crate::models::kit::Matches for Secret {
    fn matches_pure(&self, actual: &Self, window: &crate::models::kit::Window) -> bool {
        match (self, actual) {
            (Self::Known(..), Self::Known(..)) => self == actual,
            (Self::New, Self::Known(_, expires_at)) => {
                let day = TimeDelta::days(1);
                (window.start + day..=window.end + day).contains(expires_at)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: Id,
    pub email: String,
    pub password: String,
    pub timezone: String,
    pub color: Option<String>,
    pub is_verified: bool,
    pub created: When,
    pub updated: When,
    pub verification: Option<Secret>,
    pub reset: Option<Secret>,
}

matches_fields!(Account {
    id,
    email,
    password,
    timezone,
    color,
    is_verified,
    created,
    updated,
    verification,
    reset
});

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountState {
    pub account: Option<Account>,
}

matches_fields!(AccountState { account });

#[derive(Clone, Debug)]
pub enum AccountOperation {
    Register(String, String, Option<String>),
    Login(String, String),
    Verify(String),
    ResetPassword(String, String),
    Me,
    SetTimezone(String),
    SetColor(Option<String>),
}

#[derive(Clone, Debug)]
pub enum AccountReply {
    Nothing,
    Account(Box<Account>),
    Registered(String),
}

impl crate::models::kit::Matches for AccountReply {
    fn matches_pure(&self, actual: &Self, window: &crate::models::kit::Window) -> bool {
        match (self, actual) {
            (Self::Nothing, Self::Nothing) => true,
            (Self::Registered(email), Self::Registered(actual)) => email == actual,
            (Self::Account(expected), Self::Account(actual)) => {
                let shown = |account: &Account| Account {
                    verification: None,
                    reset: None,
                    ..account.clone()
                };
                shown(expected).matches_pure(&shown(actual), window)
            }
            _ => false,
        }
    }
}

type Outcome = Result<AccountReply, &'static str>;

const SPECIAL: &str = "!@#$%^&*()_+-=[]{};':\"\\|,.<>/?";
const ZONE_INVALID: &str = "Invalid timezone";

pub fn hashed_pure(password: &str) -> String {
    format!("hash of {password}")
}

fn check_password_pure(password: &str) -> Result<(), &'static str> {
    if password.chars().count() < 8 {
        return Err("Password must be at least 8 characters long");
    }
    if !password.contains(|letter: char| letter.is_ascii_uppercase()) {
        return Err("Password must contain at least one uppercase letter");
    }
    if !password.contains(|letter: char| letter.is_ascii_digit()) {
        return Err("Password must contain at least one number");
    }
    if !password.contains(|letter| SPECIAL.contains(letter)) {
        return Err("Password must contain at least one special character");
    }
    Ok(())
}

fn check_login_pure(email: &str, password: &str) -> Result<(), &'static str> {
    if email.trim().is_empty() {
        return Err("Email is required");
    }
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2
        || parts
            .iter()
            .any(|part| part.is_empty() || part.contains(' '))
    {
        return Err("Email must be valid");
    }
    if password.trim().is_empty() {
        return Err("Password is required");
    }
    Ok(())
}

fn is_zone_pure(name: &str) -> bool {
    chrono_tz::TZ_VARIANTS
        .iter()
        .any(|zone| zone.name() == name)
}

impl AccountState {
    fn register(&mut self, email: &str, password: &str, zone: Option<&String>) -> Outcome {
        check_login_pure(email, password)?;
        if self.account.is_some() {
            return Err("Email already exists");
        }
        check_password_pure(password)?;
        let timezone = zone.map_or("UTC", String::as_str).to_owned();
        if !is_zone_pure(&timezone) {
            return Err(ZONE_INVALID);
        }
        self.account = Some(Account {
            id: Id::New,
            email: email.to_owned(),
            password: hashed_pure(password),
            timezone,
            color: None,
            is_verified: false,
            created: When::Now,
            updated: When::Now,
            verification: Some(Secret::New),
            reset: None,
        });
        Ok(AccountReply::Registered(email.to_owned()))
    }

    fn login_pure(&self, email: &str, password: &str) -> Outcome {
        check_login_pure(email, password)?;
        let account = self.account.as_ref();
        let account = account.filter(|account| account.password == hashed_pure(password));
        let account = account.ok_or("Invalid email or password")?;
        if !account.is_verified {
            return Err("Email not verified. Please check your inbox for verification email.");
        }
        Ok(AccountReply::Account(Box::new(account.clone())))
    }

    fn verify(&mut self, token: &str, now: DateTime<Utc>) -> Outcome {
        if token.trim().is_empty() {
            return Err("Token is required");
        }
        let invalid = "This verification link is invalid or has already been used. \
             If you already verified your email, you can login now.";
        let account = self.account.as_mut().ok_or(invalid)?;
        match account.verification {
            Some(Secret::Known(hash, expires_at)) if hash == token_hash_pure(token) => {
                if expires_at < now {
                    return Err("Verification token has expired");
                }
            }
            _ => return Err(invalid),
        }
        account.is_verified = true;
        account.verification = None;
        account.updated = When::Now;
        Ok(AccountReply::Nothing)
    }

    fn reset_password(&mut self, token: &str, password: &str, now: DateTime<Utc>) -> Outcome {
        if token.trim().is_empty() {
            return Err("Token is required");
        }
        if password.trim().is_empty() {
            return Err("New password is required");
        }
        let invalid = "Invalid or expired token";
        let account = self.account.as_mut().ok_or(invalid)?;
        match account.reset {
            Some(Secret::Known(hash, expires_at)) if hash == token_hash_pure(token) => {
                if expires_at < now {
                    return Err("Token has expired");
                }
            }
            _ => return Err(invalid),
        }
        check_password_pure(password)?;
        account.password = hashed_pure(password);
        account.reset = None;
        account.updated = When::Now;
        Ok(AccountReply::Nothing)
    }

    fn change(&mut self, edit: impl Fn(&mut Account)) -> Outcome {
        let account = self.account.as_mut().ok_or("User not found")?;
        edit(account);
        account.updated = When::Now;
        Ok(AccountReply::Account(Box::new(account.clone())))
    }

    pub fn apply(&mut self, operation: &AccountOperation, now: DateTime<Utc>) -> Outcome {
        match operation {
            AccountOperation::Register(email, password, timezone) => {
                self.register(email, password, timezone.as_ref())
            }
            AccountOperation::Login(email, password) => self.login_pure(email, password),
            AccountOperation::Verify(token) => self.verify(token, now),
            AccountOperation::ResetPassword(token, password) => {
                self.reset_password(token, password, now)
            }
            AccountOperation::Me => {
                let account = self.account.clone().ok_or("User not found")?;
                Ok(AccountReply::Account(Box::new(account)))
            }
            AccountOperation::SetTimezone(timezone) => {
                if !is_zone_pure(timezone) {
                    return Err(ZONE_INVALID);
                }
                self.change(|account| account.timezone.clone_from(timezone))
            }
            AccountOperation::SetColor(color) => {
                let is_hex = |color: &String| {
                    color.len() == 7
                        && color.starts_with('#')
                        && u32::from_str_radix(&color[1..], 16).is_ok()
                };
                if color.as_ref().is_some_and(|color| !is_hex(color)) {
                    return Err("Invalid accent color format. Must be a hex color like #4CAF50");
                }
                self.change(|account| account.color.clone_from(color))
            }
        }
    }
}

pub fn account_pure(user: &identity::model::User) -> Account {
    Account {
        id: Id::Known(user.id.expect("stored users have ids")),
        email: user.email.clone(),
        password: user.password_hash.clone(),
        timezone: user.timezone.clone(),
        color: user.accent_color.clone(),
        is_verified: user.is_verified,
        created: When::Known(user.created_at),
        updated: When::Known(user.updated_at),
        verification: None,
        reset: None,
    }
}

pub fn state_pure(tables: &IdentityTables, email_key: &str) -> AccountState {
    let account = tables.user_by_email(email_key).map(|user| {
        let id = user.id.expect("stored users have ids");
        let secret = |kind: TokenKind| {
            let token = tables.tokens.get(&(kind, id))?;
            Some(Secret::Known(token.token_hash, token.expires_at))
        };
        Account {
            verification: secret(TokenKind::Verification),
            reset: secret(TokenKind::Reset),
            ..account_pure(user)
        }
    });
    AccountState { account }
}
