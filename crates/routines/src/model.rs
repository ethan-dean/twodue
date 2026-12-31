use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Routine {
    pub id: i32,
    pub user_id: i32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: Option<i32>,
    pub routine_id: i32,
    pub text: String,
    pub notes: Option<String>,
    pub position: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub id: Option<i32>,
    pub routine_id: i32,
    pub day_of_week: i32,
    pub prompt_time: Option<NaiveTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    InProgress,
    Completed,
    Abandoned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    Completed,
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Execution {
    pub id: Option<i32>,
    pub user_id: i32,
    pub routine_id: i32,
    pub date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: ExecutionStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepCompletion {
    pub id: Option<i32>,
    pub execution_id: i32,
    pub step_id: i32,
    pub status: StepStatus,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutineAction {
    RoutineCreated,
    RoutineUpdated,
    RoutineDeleted,
    ExecutionStarted,
    ExecutionCompleted,
    ExecutionAbandoned,
    StepCompleted,
    PromptDismissed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineEvent {
    pub user_id: i32,
    pub version: i32,
    pub routine_id: Option<i32>,
    pub action: RoutineAction,
    pub at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineSummary {
    pub routine: Routine,
    pub step_count: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineDetail {
    pub routine: Routine,
    pub steps: Vec<Step>,
    pub schedules: Vec<Schedule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub routine: Routine,
    pub step_count: i32,
    pub scheduled_time: Option<NaiveTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepResult {
    pub completion: StepCompletion,
    pub step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepCounts {
    pub total: i32,
    pub completed: i32,
    pub skipped: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionDetail {
    pub execution: Execution,
    pub routine_name: String,
    pub steps: Vec<StepResult>,
    pub counts: StepCounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub execution: Execution,
    pub counts: StepCounts,
}

pub const fn execution_status_name_pure(status: ExecutionStatus) -> &'static str {
    match status {
        ExecutionStatus::InProgress => "IN_PROGRESS",
        ExecutionStatus::Completed => "COMPLETED",
        ExecutionStatus::Abandoned => "ABANDONED",
    }
}

pub fn execution_status_from_name_pure(name: &str) -> Option<ExecutionStatus> {
    match name {
        "IN_PROGRESS" => Some(ExecutionStatus::InProgress),
        "COMPLETED" => Some(ExecutionStatus::Completed),
        "ABANDONED" => Some(ExecutionStatus::Abandoned),
        _ => None,
    }
}

pub const fn step_status_name_pure(status: StepStatus) -> &'static str {
    match status {
        StepStatus::Pending => "PENDING",
        StepStatus::Completed => "COMPLETED",
        StepStatus::Skipped => "SKIPPED",
    }
}

pub fn step_status_from_name_pure(name: &str) -> Option<StepStatus> {
    match name {
        "PENDING" => Some(StepStatus::Pending),
        "COMPLETED" => Some(StepStatus::Completed),
        "SKIPPED" => Some(StepStatus::Skipped),
        _ => None,
    }
}

pub fn count_pure<Item>(items: &[Item]) -> i32 {
    i32::try_from(items.len()).expect("collections are bounded")
}
