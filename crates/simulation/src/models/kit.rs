use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Known(i32),
    New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Known(DateTime<Utc>),
    Now,
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub id_first_new: i32,
}

pub trait Matches {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool;
}

impl Matches for Id {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Known(expected), Self::Known(actual)) => expected == actual,
            (Self::New, Self::Known(actual)) => *actual >= window.id_first_new,
            _ => false,
        }
    }
}

impl Matches for When {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Known(expected), Self::Known(actual)) => expected == actual,
            (Self::Now, Self::Known(actual)) => (window.start..=window.end).contains(actual),
            _ => false,
        }
    }
}

impl<Item: Matches> Matches for Option<Item> {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (None, None) => true,
            (Some(expected), Some(actual)) => expected.matches_pure(actual, window),
            _ => false,
        }
    }
}

impl<Item: Matches> Matches for Vec<Item> {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        self.len() == actual.len()
            && self
                .iter()
                .zip(actual)
                .all(|(item, actual)| item.matches_pure(actual, window))
    }
}

impl<Key: Ord, Item: Matches> Matches for BTreeMap<Key, Item> {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        self.keys().eq(actual.keys())
            && self
                .values()
                .zip(actual.values())
                .all(|(item, actual)| item.matches_pure(actual, window))
    }
}

impl<Item: Ord> Matches for BTreeSet<Item> {
    fn matches_pure(&self, actual: &Self, _window: &Window) -> bool {
        self == actual
    }
}

macro_rules! matches_exactly {
    ($($name:ty),* $(,)?) => {
        $(impl $crate::models::kit::Matches for $name {
            fn matches_pure(
                &self,
                actual: &Self,
                _window: &$crate::models::kit::Window,
            ) -> bool {
                self == actual
            }
        })*
    };
}

macro_rules! matches_fields {
    ($name:ident { $($field:ident),* $(,)? }) => {
        impl $crate::models::kit::Matches for $name {
            fn matches_pure(
                &self,
                actual: &Self,
                window: &$crate::models::kit::Window,
            ) -> bool {
                $($crate::models::kit::Matches::matches_pure(
                    &self.$field,
                    &actual.$field,
                    window,
                ))&&*
            }
        }
    };
}

pub(crate) use matches_exactly;
pub(crate) use matches_fields;

matches_exactly!(
    bool,
    i32,
    i64,
    u32,
    usize,
    String,
    &'static str,
    NaiveDate,
    NaiveTime
);

pub fn at_pure(index: usize) -> i32 {
    i32::try_from(index).expect("model collections are small") + 1
}

pub fn index_pure(position: i32) -> usize {
    usize::try_from(position).expect("checked to be positive")
}

pub fn check_words_pure(
    text: &str,
    limit: usize,
    required: &'static str,
    too_long: &'static str,
) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err(required);
    }
    if text.chars().count() > limit {
        return Err(too_long);
    }
    Ok(())
}

const INPUT_ERRORS: [&str; 10] = [
    TEXT_REQUIRED,
    TEXT_TOO_LONG,
    LIST_NAME_REQUIRED,
    LIST_NAME_TOO_LONG,
    NAME_REQUIRED,
    NAME_TOO_LONG,
    NOTES_TOO_LONG,
    DAY_OUT_OF_RANGE,
    DAY_REPEATED,
    ACTION_REQUIRED,
];

pub fn is_input_error_pure(message: &str) -> bool {
    INPUT_ERRORS.contains(&message)
}

pub const LIST_NAME_REQUIRED: &str = "List name is required";
pub const LIST_NAME_TOO_LONG: &str = "List name must be at most 100 characters";
pub const NAME_REQUIRED: &str = "Name is required";
pub const NAME_TOO_LONG: &str = "Name must be at most 255 characters";
pub const NOTES_TOO_LONG: &str = "Notes must be at most 10000 characters";
pub const DAY_OUT_OF_RANGE: &str = "Day of week must be between 0 (Sunday) and 6 (Saturday)";
pub const DAY_REPEATED: &str = "Day of week must not repeat";
pub const ACTION_REQUIRED: &str = "Action is required";
pub const TEXT_REQUIRED: &str = "Text is required";
pub const TEXT_TOO_LONG: &str = "Text must be at most 500 characters";
pub const POSITION_NEGATIVE: &str = "Position must be non-negative";
pub const POSITION_OUT_OF_RANGE: &str = "Position is out of range";

pub fn check_item_text_pure(text: &str) -> Result<(), &'static str> {
    check_words_pure(text, 500, TEXT_REQUIRED, TEXT_TOO_LONG)
}
