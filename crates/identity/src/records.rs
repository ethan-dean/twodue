use chrono::{DateTime, SubsecRound, Utc};
use contracts::wire::{ListItemRecord, ListsData, RoutinesData, TodosData};
use foundation::fault::{Fault, public_message_pure};
use foundation::graphql::{format_instant_pure, parse_date_pure};
use foundation::text::{TextRule, check_text_pure};
use serde_json::Value;

use crate::messages;

pub const IMPORT_BYTES_MAX: u64 = 10_000_000;
pub const IMPORT_RECORDS_MAX: u32 = 100_000;
const QUOTED_CHARACTERS_MAX: usize = 100;

pub const LIST_NAME: TextRule = TextRule {
    required: "List name is required",
    too_long: "List name must be at most 100 characters",
    characters_max: 100,
};

pub const ROUTINE_NAME: TextRule = TextRule {
    required: "Name is required",
    too_long: "Name must be at most 255 characters",
    characters_max: 255,
};

pub struct Records {
    pub todos: TodosData,
    pub lists: ListsData,
    pub routines: RoutinesData,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub todos: i32,
    pub recurring: i32,
    pub skips: i32,
    pub lists: i32,
    pub list_items: i32,
    pub routines: i32,
    pub routine_steps: i32,
    pub warnings: Vec<String>,
}

#[derive(Default)]
struct ByteCounter {
    count: u64,
}

impl std::io::Write for ByteCounter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.count += u64::try_from(bytes.len()).expect("lengths fit in u64");
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn check_bounds_pure(data: &Value) -> Result<(), Fault> {
    let mut counter = ByteCounter::default();
    serde_json::to_writer(&mut counter, data).map_err(Fault::internal_pure)?;
    if counter.count > IMPORT_BYTES_MAX {
        return Err(Fault::rejected_pure(messages::IMPORT_TOO_LARGE));
    }
    let records_max = usize::try_from(IMPORT_RECORDS_MAX).expect("limit fits in usize");
    if count_elements_pure(data) > records_max {
        return Err(Fault::rejected_pure(messages::IMPORT_TOO_MANY));
    }
    Ok(())
}

fn count_elements_pure(data: &Value) -> usize {
    let mut count = 0;
    let mut pending = vec![data];
    while let Some(value) = pending.pop() {
        match value {
            Value::Array(items) => {
                count += items.len();
                pending.extend(
                    items
                        .iter()
                        .filter(|item| item.is_array() || item.is_object()),
                );
            }
            Value::Object(fields) => {
                pending.extend(
                    fields
                        .values()
                        .filter(|item| item.is_array() || item.is_object()),
                );
            }
            _ => {}
        }
    }
    count
}

pub fn empty_records_pure(user_id: i32) -> Records {
    assert!(user_id > 0);
    Records {
        todos: TodosData {
            user_id,
            ..Default::default()
        },
        lists: ListsData {
            user_id,
            ..Default::default()
        },
        routines: RoutinesData {
            user_id,
            ..Default::default()
        },
        warnings: Vec::new(),
    }
}

pub fn count_pure<Item>(items: &[Item]) -> i32 {
    i32::try_from(items.len()).expect("imports are bounded")
}

pub fn section_pure<'data>(data: &'data Value, key: &str) -> Result<&'data [Value], String> {
    match data.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(format!("{key} is not a list")),
    }
}

pub fn text_pure(record: &Value, key: &str) -> String {
    optional_text_pure(record, key).unwrap_or_default()
}

pub fn optional_text_pure(record: &Value, key: &str) -> Option<String> {
    match record.get(key)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn integer_pure(record: &Value, key: &str) -> Option<i64> {
    record.get(key)?.as_i64()
}

pub fn flag_pure(record: &Value, key: &str) -> bool {
    record.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn quoted_pure(text: &str) -> String {
    match text.char_indices().nth(QUOTED_CHARACTERS_MAX) {
        None => text.to_owned(),
        Some((end, _)) => format!("{}…", &text[..end]),
    }
}

pub fn valid_text_pure(text: String, rule: TextRule) -> Result<String, String> {
    match check_text_pure(&text, rule) {
        Ok(()) => Ok(text),
        Err(fault) => Err(public_message_pure(&fault).to_owned()),
    }
}

pub fn valid_date_pure(record: &Value, key: &str) -> Result<String, String> {
    let text = text_pure(record, key);
    match parse_date_pure(&text) {
        Some(date) => Ok(date.to_string()),
        None => Err(format!("{key} is not a valid date")),
    }
}

pub fn completed_at_pure(record: &Value, is_completed: bool) -> Result<Option<String>, String> {
    let Some(text) = optional_text_pure(record, "completedAt").filter(|_| is_completed) else {
        return Ok(None);
    };
    match DateTime::parse_from_rfc3339(&text) {
        Ok(instant) => {
            let instant = instant.with_timezone(&Utc).trunc_subsecs(6);
            Ok(Some(format_instant_pure(instant)))
        }
        Err(_) => Err("completedAt is not a valid time".to_owned()),
    }
}

pub fn by_position_pure<Record>(
    records: Vec<(Option<i64>, Record)>,
    place: impl Fn(&mut Record, i32),
) -> Vec<Record> {
    let mut records = records;
    records.sort_by_key(|(position, _)| (position.is_none(), *position));
    let mut placed = Vec::with_capacity(records.len());
    for (index, (_, mut record)) in records.into_iter().enumerate() {
        place(
            &mut record,
            i32::try_from(index).expect("imports are bounded") + 1,
        );
        placed.push(record);
    }
    placed
}

pub fn placed_items_pure(items: Vec<(Option<i64>, ListItemRecord)>) -> Vec<ListItemRecord> {
    by_position_pure(items, |item, position| item.position = position)
}
