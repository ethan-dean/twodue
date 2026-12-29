use std::collections::BTreeMap;
use std::net::SocketAddr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingError {
    pub name: String,
    pub problem: &'static str,
}

impl From<SettingError> for String {
    fn from(error: SettingError) -> Self {
        format!("setting {} {}", error.name, error.problem)
    }
}

pub struct Settings {
    values: BTreeMap<String, String>,
}

impl Settings {
    pub fn from_environment() -> Self {
        let values = std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        Self { values }
    }

    pub fn text_pure(&self, name: &str) -> Result<String, SettingError> {
        match self.values.get(name) {
            None => Err(error_pure(name, "is missing")),
            Some(value) if value.trim().is_empty() => Err(error_pure(name, "is empty")),
            Some(value) => Ok(value.clone()),
        }
    }

    pub fn url_pure(&self, name: &str, schemes: &[&str]) -> Result<String, SettingError> {
        let value = self.text_pure(name)?;
        let known = schemes.iter().any(|scheme| {
            value
                .strip_prefix(scheme)
                .is_some_and(|rest| rest.starts_with("://") && rest.len() > 3)
        });
        if known {
            Ok(value)
        } else {
            Err(error_pure(name, "is not a valid URL"))
        }
    }

    pub fn address_pure(&self, name: &str) -> Result<SocketAddr, SettingError> {
        self.text_pure(name)?
            .parse()
            .map_err(|_| error_pure(name, "is not an address and port"))
    }

    pub fn count_pure(&self, name: &str, minimum: u32, maximum: u32) -> Result<u32, SettingError> {
        assert!(minimum <= maximum);
        match self.text_pure(name)?.parse::<u32>() {
            Ok(value) if (minimum..=maximum).contains(&value) => Ok(value),
            Ok(_) => Err(error_pure(name, "is out of range")),
            Err(_) => Err(error_pure(name, "is not a number")),
        }
    }

    pub fn flag_pure(&self, name: &str) -> Result<bool, SettingError> {
        match self.text_pure(name)?.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(error_pure(name, "must be true or false")),
        }
    }
}

fn error_pure(name: &str, problem: &'static str) -> SettingError {
    assert!(!name.is_empty());
    SettingError {
        name: name.to_owned(),
        problem,
    }
}
