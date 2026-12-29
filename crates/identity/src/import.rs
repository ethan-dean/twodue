use chrono::{DateTime, NaiveDate, Utc};
use contracts::wire::{
    ListItemRecord, ListRecord, RecurringRecord, RoutineRecord, ScheduleRecord, SkipRecord,
    StepRecord, TodoRecord,
};
use foundation::fault::Fault;
use foundation::graphql::parse_time_pure;
use foundation::text::{ITEM_TEXT, is_too_long_pure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::messages;
use crate::records::{
    LIST_NAME, ROUTINE_NAME, Records, Stats, by_position_pure, check_bounds_pure,
    completed_at_pure, count_pure, empty_records_pure, flag_pure, integer_pure, optional_text_pure,
    placed_items_pure, quoted_pure, section_pure, text_pure, valid_date_pure, valid_text_pure,
};
use crate::service::IdentityService;
use crate::teuxdeux::teuxdeux_records_pure;

const NOTES_CHARACTERS_MAX: u32 = 10_000;
const RECURRENCE_TYPES: [&str; 5] = ["DAILY", "WEEKLY", "BIWEEKLY", "MONTHLY", "YEARLY"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Todue,
    Teuxdeux,
}

pub struct Outcome {
    pub is_success: bool,
    pub message: String,
    pub stats: Option<Stats>,
}

type References = BTreeMap<i64, i32>;
type Instances = BTreeSet<(i32, String)>;

fn recurring_pure(record: &Value, id: i32) -> Result<RecurringRecord, String> {
    let recurrence_type = text_pure(record, "recurrenceType");
    if !RECURRENCE_TYPES.contains(&recurrence_type.as_str()) {
        return Err("recurrenceType is not known".to_owned());
    }
    let end_date = match optional_text_pure(record, "endDate") {
        None => None,
        Some(_) => Some(valid_date_pure(record, "endDate")?),
    };
    Ok(RecurringRecord {
        id,
        text: valid_text_pure(text_pure(record, "text"), ITEM_TEXT)?,
        recurrence_type,
        start_date: valid_date_pure(record, "startDate")?,
        end_date,
    })
}

fn skip_pure(
    record: &Value,
    references: &References,
    seen: &Instances,
) -> Result<SkipRecord, String> {
    let reference = integer_pure(record, "recurringTodoRef");
    let recurring_id = reference
        .and_then(|reference| references.get(&reference))
        .copied();
    let recurring_id = recurring_id.ok_or("its recurring todo was not imported")?;
    let date = valid_date_pure(record, "skipDate")?;
    if seen.contains(&(recurring_id, date.clone())) {
        return Err("it is listed twice".to_owned());
    }
    Ok(SkipRecord { recurring_id, date })
}

fn todo_pure(
    record: &Value,
    references: &References,
    seen: &Instances,
) -> Result<TodoRecord, String> {
    let is_completed = flag_pure(record, "isCompleted");
    let reference = integer_pure(record, "recurringTodoRef");
    let recurring_id = reference
        .and_then(|reference| references.get(&reference))
        .copied();
    let todo = TodoRecord {
        id: 0,
        text: valid_text_pure(text_pure(record, "text"), ITEM_TEXT)?,
        assigned_date: valid_date_pure(record, "assignedDate")?,
        instance_date: valid_date_pure(record, "instanceDate")?,
        position: 0,
        recurring_id,
        is_completed,
        completed_at: completed_at_pure(record, is_completed)?,
        is_rolled_over: flag_pure(record, "isRolledOver"),
    };
    if let Some(recurring_id) = recurring_id
        && seen.contains(&(recurring_id, todo.instance_date.clone()))
    {
        return Err("its recurring todo already has one on this date".to_owned());
    }
    Ok(todo)
}

fn read_todos_pure(data: &Value, mut records: Records) -> Result<Records, String> {
    let mut references = References::new();
    for record in section_pure(data, "recurringTodos")? {
        let id = count_pure(&records.todos.recurring) + 1;
        match recurring_pure(record, id) {
            Ok(recurring) => {
                records.todos.recurring.push(recurring);
                if let Some(reference) = integer_pure(record, "exportRef") {
                    references.insert(reference, id);
                }
            }
            Err(reason) => records
                .warnings
                .push(warning_pure("recurring todo", record, &reason)),
        }
    }
    let mut skipped = Instances::new();
    for record in section_pure(data, "skipRecurring")? {
        match skip_pure(record, &references, &skipped) {
            Ok(skip) => {
                skipped.insert((skip.recurring_id, skip.date.clone()));
                records.todos.skips.push(skip);
            }
            Err(reason) => {
                records
                    .warnings
                    .push(format!("Failed to import skip recurring: {reason}"));
            }
        }
    }
    let mut stored = Instances::new();
    let mut todos = Vec::new();
    for record in section_pure(data, "todos")? {
        match todo_pure(record, &references, &stored) {
            Ok(todo) => {
                let instance = todo.recurring_id.map(|id| (id, todo.instance_date.clone()));
                stored.extend(instance);
                todos.push((integer_pure(record, "position"), todo));
            }
            Err(reason) => records.warnings.push(warning_pure("todo", record, &reason)),
        }
    }
    records.todos.todos = by_position_pure(todos, |todo, position| todo.position = position);
    Ok(records)
}

pub fn warning_pure(kind: &str, record: &Value, reason: &str) -> String {
    let name = ["text", "listName", "name"]
        .iter()
        .find_map(|key| optional_text_pure(record, key))
        .unwrap_or_default();
    format!("Failed to import {kind}: {} - {reason}", quoted_pure(&name))
}

fn item_pure(record: &Value) -> Result<ListItemRecord, String> {
    let is_completed = flag_pure(record, "isCompleted");
    Ok(ListItemRecord {
        id: 0,
        text: valid_text_pure(text_pure(record, "text"), ITEM_TEXT)?,
        is_completed,
        completed_at: completed_at_pure(record, is_completed)?,
        position: 0,
    })
}

type Read<Record> = Result<(Record, Vec<String>), String>;

fn list_pure(record: &Value) -> Read<ListRecord> {
    let mut warnings = Vec::new();
    let name = valid_text_pure(text_pure(record, "listName"), LIST_NAME)?;
    let mut items = Vec::new();
    for item in section_pure(record, "todos")? {
        match item_pure(item) {
            Ok(read) => items.push((integer_pure(item, "position"), read)),
            Err(reason) => warnings.push(warning_pure("list todo", item, &reason)),
        }
    }
    let list = ListRecord {
        id: 0,
        name,
        items: placed_items_pure(items),
    };
    Ok((list, warnings))
}

fn step_pure(record: &Value) -> Result<StepRecord, String> {
    let notes = optional_text_pure(record, "notes").map(|notes| notes.replace('\0', ""));
    if notes
        .as_deref()
        .is_some_and(|notes| is_too_long_pure(notes, NOTES_CHARACTERS_MAX))
    {
        return Err("Notes must be at most 10000 characters".to_owned());
    }
    let text = valid_text_pure(text_pure(record, "text"), ITEM_TEXT)?;
    Ok(StepRecord {
        id: 0,
        text,
        notes,
        position: 0,
    })
}

fn schedule_pure(record: &Value, days: &BTreeSet<i32>) -> Result<ScheduleRecord, String> {
    let day = integer_pure(record, "dayOfWeek").filter(|day| (0..=6).contains(day));
    let day = day.ok_or("Day of week must be between 0 (Sunday) and 6 (Saturday)")?;
    let day_of_week = i32::try_from(day).expect("days are bounded");
    if days.contains(&day_of_week) {
        return Err("Day of week must not repeat".to_owned());
    }
    let prompt_time = optional_text_pure(record, "promptTime");
    if prompt_time
        .as_deref()
        .is_some_and(|time| parse_time_pure(time).is_none())
    {
        return Err("promptTime is not a valid time".to_owned());
    }
    Ok(ScheduleRecord {
        day_of_week,
        prompt_time,
    })
}

fn routine_pure(record: &Value) -> Read<RoutineRecord> {
    let mut warnings = Vec::new();
    let name = valid_text_pure(text_pure(record, "name"), ROUTINE_NAME)?;
    let mut steps = Vec::new();
    for step in section_pure(record, "steps")? {
        match step_pure(step) {
            Ok(read) => steps.push((integer_pure(step, "position"), read)),
            Err(reason) => warnings.push(warning_pure("routine step", step, &reason)),
        }
    }
    let mut days = BTreeSet::new();
    let mut schedules = Vec::new();
    for schedule in section_pure(record, "schedules")? {
        match schedule_pure(schedule, &days) {
            Ok(schedule) => {
                days.insert(schedule.day_of_week);
                schedules.push(schedule);
            }
            Err(reason) => warnings.push(format!("Failed to import routine schedule: {reason}")),
        }
    }
    let steps = by_position_pure(steps, |step, position| step.position = position);
    let routine = RoutineRecord {
        id: 0,
        name,
        steps,
        schedules,
    };
    Ok((routine, warnings))
}

pub fn todue_records_pure(user_id: i32, data: &Value) -> Result<Records, String> {
    if !data.is_object() {
        return Err(messages::NOT_AN_OBJECT.to_owned());
    }
    let mut records = read_todos_pure(data, empty_records_pure(user_id))?;
    for record in section_pure(data, "laterLists")? {
        match list_pure(record) {
            Ok((list, warnings)) => {
                records.lists.lists.push(list);
                records.warnings.extend(warnings);
            }
            Err(reason) => records
                .warnings
                .push(warning_pure("later list", record, &reason)),
        }
    }
    for record in section_pure(data, "routines")? {
        match routine_pure(record) {
            Ok((routine, warnings)) => {
                records.routines.routines.push(routine);
                records.warnings.extend(warnings);
            }
            Err(reason) => records
                .warnings
                .push(warning_pure("routine", record, &reason)),
        }
    }
    Ok(records)
}

pub fn convert_pure(
    user_id: i32,
    format: Format,
    data: &Value,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Records, String> {
    match format {
        Format::Todue => todue_records_pure(user_id, data)
            .map_err(|reason| format!("Failed to parse Todue data: {reason}")),
        Format::Teuxdeux => teuxdeux_records_pure(user_id, data, today, now),
    }
}

fn failure_pure(part: &str, earlier: &[&str], stats: Stats) -> Outcome {
    let imported = if earlier.is_empty() {
        String::new()
    } else {
        format!(" Already imported: {}.", earlier.join(", "))
    };
    let message = format!(
        "Import failed while saving {part}, which may or may not have been saved.{imported} \
         Check your data before importing again, since importing twice creates duplicates."
    );
    Outcome {
        is_success: false,
        message,
        stats: Some(stats),
    }
}

impl IdentityService {
    pub async fn import(
        &self,
        user_id: i32,
        format: Format,
        data: Value,
    ) -> Result<Outcome, Fault> {
        check_bounds_pure(&data)?;
        let today = self.today(user_id).await?;
        let records = match convert_pure(user_id, format, &data, today, self.clock.now()) {
            Ok(records) => records,
            Err(message) => {
                return Ok(Outcome {
                    is_success: false,
                    message,
                    stats: None,
                });
            }
        };
        drop(data);
        self.save_records(records).await
    }

    async fn save_records(&self, records: Records) -> Result<Outcome, Fault> {
        let Records {
            todos,
            lists,
            routines,
            warnings,
        } = records;
        let mut stats = Stats {
            warnings,
            ..Stats::default()
        };
        let mut earlier = Vec::new();
        let counts = (
            count_pure(&todos.todos),
            count_pure(&todos.recurring),
            count_pure(&todos.skips),
        );
        if counts.0 + counts.1 > 0 {
            if let Err(fault) = self.todos.import(todos).await {
                tracing::debug!(?fault, "todos could not be imported");
                return Ok(failure_pure("todos", &earlier, stats));
            }
            earlier.push("todos");
        }
        (stats.todos, stats.recurring, stats.skips) = counts;
        let list_count = count_pure(&lists.lists);
        let item_count = lists.lists.iter().map(|list| count_pure(&list.items)).sum();
        if list_count > 0 {
            if let Err(fault) = self.lists.import(lists).await {
                tracing::debug!(?fault, "lists could not be imported");
                return Ok(failure_pure("later lists", &earlier, stats));
            }
            earlier.push("later lists");
        }
        (stats.lists, stats.list_items) = (list_count, item_count);
        let routine_count = count_pure(&routines.routines);
        let step_count = routines
            .routines
            .iter()
            .map(|item| count_pure(&item.steps))
            .sum();
        if routine_count > 0
            && let Err(fault) = self.routines.import(routines).await
        {
            tracing::debug!(?fault, "routines could not be imported");
            return Ok(failure_pure("routines", &earlier, stats));
        }
        (stats.routines, stats.routine_steps) = (routine_count, step_count);
        let message = messages::IMPORTED.to_owned();
        Ok(Outcome {
            is_success: true,
            message,
            stats: Some(stats),
        })
    }
}
