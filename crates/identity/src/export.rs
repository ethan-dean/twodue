use chrono::{DateTime, Utc};
use contracts::wire::{ListsData, RoutinesData, TodosData};
use foundation::fault::Fault;
use foundation::graphql::format_instant_pure;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::service::IdentityService;

const VERSION: &str = "1.0";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub version: String,
    pub exported_at: String,
    pub user_timezone: String,
    pub todos: Vec<ExportTodo>,
    pub recurring_todos: Vec<ExportRecurring>,
    pub skip_recurring: Vec<ExportSkip>,
    pub later_lists: Vec<ExportList>,
    pub routines: Vec<ExportRoutine>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTodo {
    pub id: i32,
    pub text: String,
    pub assigned_date: String,
    pub instance_date: String,
    pub position: i32,
    pub recurring_todo_ref: Option<i32>,
    pub is_completed: bool,
    pub completed_at: Option<String>,
    pub is_rolled_over: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRecurring {
    pub id: i32,
    pub export_ref: i32,
    pub text: String,
    pub recurrence_type: String,
    pub start_date: String,
    pub end_date: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSkip {
    pub recurring_todo_ref: i32,
    pub skip_date: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportList {
    pub id: i32,
    pub list_name: String,
    pub todos: Vec<ExportListTodo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportListTodo {
    pub id: i32,
    pub text: String,
    pub is_completed: bool,
    pub completed_at: Option<String>,
    pub position: i32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRoutine {
    pub id: i32,
    pub name: String,
    pub steps: Vec<ExportStep>,
    pub schedules: Vec<ExportSchedule>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportStep {
    pub id: i32,
    pub text: String,
    pub notes: Option<String>,
    pub position: i32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSchedule {
    pub day_of_week: i32,
    pub prompt_time: Option<String>,
}

type TodoSections = (Vec<ExportTodo>, Vec<ExportRecurring>, Vec<ExportSkip>);

fn todo_sections_pure(data: TodosData) -> TodoSections {
    let references: BTreeMap<i32, i32> = data
        .recurring
        .iter()
        .map(|recurring| recurring.id)
        .zip(1..)
        .collect();
    let recurring = data.recurring.into_iter().map(|recurring| ExportRecurring {
        id: recurring.id,
        export_ref: references[&recurring.id],
        text: recurring.text,
        recurrence_type: recurring.recurrence_type,
        start_date: recurring.start_date,
        end_date: recurring.end_date,
    });
    let skips = data.skips.into_iter().map(|skip| ExportSkip {
        recurring_todo_ref: references[&skip.recurring_id],
        skip_date: skip.date,
    });
    let todos = data.todos.into_iter().map(|todo| ExportTodo {
        id: todo.id,
        text: todo.text,
        assigned_date: todo.assigned_date,
        instance_date: todo.instance_date,
        position: todo.position,
        recurring_todo_ref: todo.recurring_id.map(|id| references[&id]),
        is_completed: todo.is_completed,
        completed_at: todo.completed_at,
        is_rolled_over: todo.is_rolled_over,
    });
    (todos.collect(), recurring.collect(), skips.collect())
}

fn lists_pure(data: ListsData) -> Vec<ExportList> {
    let lists = data.lists.into_iter().map(|list| ExportList {
        id: list.id,
        list_name: list.name,
        todos: list
            .items
            .into_iter()
            .map(|item| ExportListTodo {
                id: item.id,
                text: item.text,
                is_completed: item.is_completed,
                completed_at: item.completed_at,
                position: item.position,
            })
            .collect(),
    });
    lists.collect()
}

fn routines_pure(data: RoutinesData) -> Vec<ExportRoutine> {
    let routines = data.routines.into_iter().map(|routine| ExportRoutine {
        id: routine.id,
        name: routine.name,
        steps: routine
            .steps
            .into_iter()
            .map(|step| ExportStep {
                id: step.id,
                text: step.text,
                notes: step.notes,
                position: step.position,
            })
            .collect(),
        schedules: routine
            .schedules
            .into_iter()
            .map(|schedule| ExportSchedule {
                day_of_week: schedule.day_of_week,
                prompt_time: schedule.prompt_time,
            })
            .collect(),
    });
    routines.collect()
}

pub fn export_file_pure(
    todos: TodosData,
    lists: ListsData,
    routines: RoutinesData,
    user_timezone: String,
    now: DateTime<Utc>,
) -> ExportFile {
    assert!(todos.user_id == lists.user_id);
    assert!(todos.user_id == routines.user_id);
    let (todos, recurring_todos, skip_recurring) = todo_sections_pure(todos);
    ExportFile {
        version: VERSION.to_owned(),
        exported_at: format_instant_pure(now),
        user_timezone,
        todos,
        recurring_todos,
        skip_recurring,
        later_lists: lists_pure(lists),
        routines: routines_pure(routines),
    }
}

impl IdentityService {
    pub async fn export(&self, user_id: i32) -> Result<ExportFile, Fault> {
        let user = self.user(user_id).await?;
        let (todos, lists, routines) = futures::try_join!(
            self.todos.export(user_id),
            self.lists.export(user_id),
            self.routines.export(user_id),
        )?;
        Ok(export_file_pure(
            todos,
            lists,
            routines,
            user.timezone,
            self.clock.now(),
        ))
    }
}
