use std::borrow::Cow;

pub const CONFLICT_MESSAGE: &str = "The data was modified by another request. Please try again.";
pub const INTERNAL_MESSAGE: &str = "An unexpected error occurred. Please try again.";
pub const UNAUTHENTICATED_MESSAGE: &str = "Authentication required";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Rejected(Cow<'static, str>),
    Conflict,
    Unauthenticated,
    Internal(String),
}

impl Fault {
    pub const fn rejected_pure(message: &'static str) -> Self {
        Self::Rejected(Cow::Borrowed(message))
    }

    pub fn internal_pure(cause: impl std::fmt::Display) -> Self {
        Self::Internal(cause.to_string())
    }
}

impl From<Fault> for String {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Internal(cause) => cause,
            _ => public_message_pure(&fault).to_owned(),
        }
    }
}

pub const fn code_pure(fault: &Fault) -> &'static str {
    match fault {
        Fault::Rejected(_) => "BAD_REQUEST",
        Fault::Conflict => "CONFLICT",
        Fault::Unauthenticated => "UNAUTHENTICATED",
        Fault::Internal(_) => "INTERNAL",
    }
}

pub fn public_message_pure(fault: &Fault) -> &str {
    match fault {
        Fault::Rejected(message) => message,
        Fault::Conflict => CONFLICT_MESSAGE,
        Fault::Unauthenticated => UNAUTHENTICATED_MESSAGE,
        Fault::Internal(_) => INTERNAL_MESSAGE,
    }
}
