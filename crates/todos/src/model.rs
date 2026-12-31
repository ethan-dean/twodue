use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecurrenceType {
    Daily,
    Weekly,
    Biweekly,
    Monthly,
    Yearly,
}

pub const fn recurrence_name_pure(recurrence: RecurrenceType) -> &'static str {
    match recurrence {
        RecurrenceType::Daily => "DAILY",
        RecurrenceType::Weekly => "WEEKLY",
        RecurrenceType::Biweekly => "BIWEEKLY",
        RecurrenceType::Monthly => "MONTHLY",
        RecurrenceType::Yearly => "YEARLY",
    }
}

pub fn recurrence_from_name_pure(name: &str) -> Option<RecurrenceType> {
    match name {
        "DAILY" => Some(RecurrenceType::Daily),
        "WEEKLY" => Some(RecurrenceType::Weekly),
        "BIWEEKLY" => Some(RecurrenceType::Biweekly),
        "MONTHLY" => Some(RecurrenceType::Monthly),
        "YEARLY" => Some(RecurrenceType::Yearly),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    pub id: Option<i32>,
    pub text: String,
    pub assigned_date: NaiveDate,
    pub instance_date: NaiveDate,
    pub position: i32,
    pub recurring_todo_id: Option<i32>,
    pub completed_at: Option<DateTime<Utc>>,
    pub is_completed: bool,
    pub is_rolled_over: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recurring {
    pub id: i32,
    pub text: String,
    pub recurrence: RecurrenceType,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instance {
    pub recurring_todo_id: i32,
    pub date: NaiveDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rollover {
    pub date: NaiveDate,
    pub at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TodoChange {
    Todos(Vec<NaiveDate>),
    Recurring,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoEvent {
    pub user_id: i32,
    pub version: i32,
    pub change: TodoChange,
    pub at: DateTime<Utc>,
}

pub fn new_todo_pure(text: String, date: NaiveDate, recurring_todo_id: Option<i32>) -> Todo {
    Todo {
        id: None,
        text,
        assigned_date: date,
        instance_date: date,
        position: 0,
        recurring_todo_id,
        completed_at: None,
        is_completed: false,
        is_rolled_over: false,
    }
}

pub const fn is_virtual_pure(todo: &Todo) -> bool {
    todo.id.is_none()
}
