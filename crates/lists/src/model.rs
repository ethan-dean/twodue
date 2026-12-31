use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub id: i32,
    pub user_id: i32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: Option<i32>,
    pub list_id: i32,
    pub text: String,
    pub position: i32,
    pub is_completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListAction {
    ListCreated,
    ListUpdated,
    ListDeleted,
    TodosUpdated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListEvent {
    pub user_id: i32,
    pub version: i32,
    pub list_id: Option<i32>,
    pub action: ListAction,
    pub at: DateTime<Utc>,
}
