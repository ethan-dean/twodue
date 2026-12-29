use foundation::fault::Fault;
use foundation::text::{is_blank_pure, is_too_long_pure};
use foundation::timezones::parse_timezone_pure;
use sha2::{Digest, Sha256};
use std::fmt::Write;

use crate::messages;
use crate::model::TokenHash;

const PASSWORD_CHARACTERS_MIN: u32 = 8;
const PASSWORD_SPECIAL_CHARACTERS: &str = "!@#$%^&*()_+-=[]{};':\"\\|,.<>/?";
const EMAIL_CHARACTERS_MAX: u32 = 254;
const LOCAL_PART_CHARACTERS_MAX: u32 = 64;
const LOCAL_PART_SPECIAL_CHARACTERS: &str = "!#$%&'*+/=?^_`{|}~-";
pub const TOKEN_BYTES: usize = 32;

pub fn check_email_pure(email: &str) -> Result<(), Fault> {
    if is_blank_pure(email) {
        return Err(Fault::rejected_pure(messages::EMAIL_REQUIRED));
    }
    if is_too_long_pure(email, EMAIL_CHARACTERS_MAX) {
        return Err(Fault::rejected_pure(messages::EMAIL_INVALID));
    }
    let is_valid = email.split_once('@').is_some_and(|(local, domain)| {
        !is_too_long_pure(local, LOCAL_PART_CHARACTERS_MAX)
            && local.split('.').all(is_local_label_pure)
            && domain.split('.').all(is_domain_label_pure)
    });
    if is_valid {
        Ok(())
    } else {
        Err(Fault::rejected_pure(messages::EMAIL_INVALID))
    }
}

fn is_local_label_pure(label: &str) -> bool {
    !label.is_empty()
        && label.chars().all(|character| {
            character.is_alphanumeric() || LOCAL_PART_SPECIAL_CHARACTERS.contains(character)
        })
}

fn is_domain_label_pure(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .chars()
            .all(|character| character.is_alphanumeric() || character == '-')
}

pub fn email_key_pure(email: &str) -> String {
    email.to_lowercase()
}

pub fn email_lock_pure(email_key: &str) -> i64 {
    let digest: [u8; 32] = Sha256::digest(email_key.as_bytes()).into();
    let mut bytes = [0_u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    let lock = i64::from_be_bytes(bytes) | i64::MIN;
    assert!(lock < 0);
    lock
}

pub fn check_password_pure(password: &str) -> Result<(), Fault> {
    if password.is_empty() {
        return Err(Fault::rejected_pure(messages::PASSWORD_REQUIRED));
    }
    if !is_too_long_pure(password, PASSWORD_CHARACTERS_MIN - 1) {
        return Err(Fault::rejected_pure(messages::PASSWORD_TOO_SHORT));
    }
    if !password
        .chars()
        .any(|character| character.is_ascii_uppercase())
    {
        return Err(Fault::rejected_pure(messages::PASSWORD_UPPERCASE));
    }
    if !password.chars().any(|character| character.is_ascii_digit()) {
        return Err(Fault::rejected_pure(messages::PASSWORD_DIGIT));
    }
    if !password
        .chars()
        .any(|character| PASSWORD_SPECIAL_CHARACTERS.contains(character))
    {
        return Err(Fault::rejected_pure(messages::PASSWORD_SPECIAL));
    }
    Ok(())
}

pub fn check_timezone_pure(timezone: &str) -> Result<(), Fault> {
    match parse_timezone_pure(timezone) {
        Some(_) => Ok(()),
        None => Err(Fault::rejected_pure(messages::TIMEZONE_INVALID)),
    }
}

pub fn check_accent_color_pure(accent_color: &str) -> Result<(), Fault> {
    let digits = accent_color.strip_prefix('#');
    let is_valid = digits.is_some_and(|digits| {
        digits.len() == 6
            && digits
                .chars()
                .all(|character| character.is_ascii_hexdigit())
    });
    if is_valid {
        Ok(())
    } else {
        Err(Fault::rejected_pure(messages::ACCENT_COLOR_INVALID))
    }
}

pub fn token_text_pure(bytes: [u8; TOKEN_BYTES]) -> String {
    let mut text = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        write!(text, "{byte:02x}").expect("writing to a string succeeds");
    }
    assert!(text.len() == TOKEN_BYTES * 2);
    text
}

pub fn token_hash_pure(token: &str) -> TokenHash {
    Sha256::digest(token.as_bytes()).into()
}

pub fn timezone_names_pure() -> Vec<String> {
    let names = chrono_tz::TZ_VARIANTS
        .iter()
        .map(|timezone| timezone.name());
    let mut names: Vec<String> = names
        .filter(|name| name.contains('/'))
        .map(str::to_owned)
        .collect();
    names.sort_unstable();
    names.dedup();
    assert!(!names.is_empty());
    names
}
