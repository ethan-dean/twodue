use chrono::{DateTime, NaiveDate, Utc};
use contracts::wire::{ListItemRecord, ListRecord, RecurringRecord, TodoRecord};
use foundation::graphql::{format_instant_pure, parse_date_pure};
use foundation::text::ITEM_TEXT;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::import::warning_pure;
use crate::messages;
use crate::records::{
    LIST_NAME, Records, by_position_pure, count_pure, empty_records_pure, flag_pure, integer_pure,
    optional_text_pure, placed_items_pure, quoted_pure, section_pure, text_pure, valid_text_pure,
};

const UNTITLED: &str = "Untitled";
const DATE_BYTES: usize = "YYYY-MM-DD".len();

struct Reader {
    records: Records,
    recurring_ids: BTreeMap<String, i32>,
    instances: BTreeSet<(i32, String)>,
    today: NaiveDate,
    now: DateTime<Utc>,
}

fn recurrence_pure(rule: &str) -> Option<&'static str> {
    let rule = rule.to_uppercase();
    if rule.contains("FREQ=DAILY") {
        return Some("DAILY");
    }
    if rule.contains("FREQ=WEEKLY") {
        let is_biweekly = rule.split(';').any(|part| part.trim() == "INTERVAL=2");
        return Some(if is_biweekly { "BIWEEKLY" } else { "WEEKLY" });
    }
    if rule.contains("FREQ=MONTHLY") {
        return Some("MONTHLY");
    }
    rule.contains("FREQ=YEARLY").then_some("YEARLY")
}

fn date_pure(text: &str, today: NaiveDate) -> NaiveDate {
    let day = if text.contains('T') {
        text.get(..DATE_BYTES)
    } else {
        Some(text)
    };
    day.and_then(parse_date_pure).unwrap_or(today)
}

fn text_with_details_pure(record: &Value) -> Result<String, String> {
    let text = text_pure(record, "text");
    let details = text_pure(record, "details");
    let details = details.trim();
    let text = if details.is_empty() {
        text
    } else {
        format!("{text} [{details}]")
    };
    valid_text_pure(text, ITEM_TEXT)
}

fn read_recurring_pure(mut reader: Reader, record: &Value) -> Reader {
    let rule = text_pure(record, "recurrence_rule");
    let Some(recurrence) = recurrence_pure(&rule) else {
        let rule = quoted_pure(&rule);
        let warning = format!("Skipped recurring todo with unsupported recurrence rule: {rule}");
        reader.records.warnings.push(warning);
        return reader;
    };
    let text = match valid_text_pure(text_pure(record, "text"), ITEM_TEXT) {
        Ok(text) => text,
        Err(reason) => {
            reader
                .records
                .warnings
                .push(warning_pure("recurring todo", record, &reason));
            return reader;
        }
    };
    let id = count_pure(&reader.records.todos.recurring) + 1;
    let end_date = optional_text_pure(record, "end_date").filter(|date| !date.is_empty());
    let start_date = date_pure(&text_pure(record, "start_date"), reader.today);
    reader.records.todos.recurring.push(RecurringRecord {
        id,
        text,
        recurrence_type: recurrence.to_owned(),
        start_date: start_date.to_string(),
        end_date: end_date.map(|date| date_pure(&date, reader.today).to_string()),
    });
    if let Some(reference) = optional_text_pure(record, "id") {
        reader.recurring_ids.insert(reference, id);
    }
    reader
}

fn calendar_todo_pure(reader: &Reader, record: &Value) -> Result<TodoRecord, String> {
    let date = date_pure(&text_pure(record, "current_date"), reader.today).to_string();
    let is_completed = flag_pure(record, "done");
    let reference = optional_text_pure(record, "recurring_todo_id");
    let recurring_id = reference.and_then(|id| reader.recurring_ids.get(&id).copied());
    let text = text_with_details_pure(record)?;
    if let Some(id) = recurring_id
        && reader.instances.contains(&(id, date.clone()))
    {
        return Err("its recurring todo already has one on this date".to_owned());
    }
    Ok(TodoRecord {
        id: 0,
        text,
        assigned_date: date.clone(),
        instance_date: date,
        position: 0,
        recurring_id,
        is_completed,
        completed_at: is_completed.then(|| format_instant_pure(reader.now)),
        is_rolled_over: false,
    })
}

fn read_calendar_pure(mut reader: Reader, workspace: &Value) -> Result<Reader, String> {
    let mut todos = Vec::new();
    for record in section_pure(workspace, "calendar_todos")? {
        match calendar_todo_pure(&reader, record) {
            Ok(todo) => {
                let instance = todo.recurring_id.map(|id| (id, todo.instance_date.clone()));
                reader.instances.extend(instance);
                todos.push((integer_pure(record, "position"), todo));
            }
            Err(reason) => {
                reader
                    .records
                    .warnings
                    .push(warning_pure("todo", record, &reason));
            }
        }
    }
    let offset = count_pure(&reader.records.todos.todos);
    let placed = by_position_pure(todos, |todo, position| todo.position = offset + position);
    reader.records.todos.todos.extend(placed);
    Ok(reader)
}

fn list_todo_pure(record: &Value, now: DateTime<Utc>) -> Result<ListItemRecord, String> {
    let is_completed = flag_pure(record, "done");
    Ok(ListItemRecord {
        id: 0,
        text: text_with_details_pure(record)?,
        is_completed,
        completed_at: is_completed.then(|| format_instant_pure(now)),
        position: 0,
    })
}

type ReadList = Result<(ListRecord, Vec<String>), String>;

fn list_pure(set_name: &str, record: &Value, now: DateTime<Utc>) -> ReadList {
    let mut warnings = Vec::new();
    let name = optional_text_pure(record, "name").unwrap_or_else(|| UNTITLED.to_owned());
    let name = valid_text_pure(format!("{set_name}: {name}"), LIST_NAME)?;
    let mut items = Vec::new();
    for item in section_pure(record, "todos")? {
        match list_todo_pure(item, now) {
            Ok(read) => items.push((integer_pure(item, "position"), read)),
            Err(reason) => {
                warnings.push(warning_pure("list todo", item, &reason));
            }
        }
    }
    let list = ListRecord {
        id: 0,
        name,
        items: placed_items_pure(items),
    };
    Ok((list, warnings))
}

fn read_workspace_pure(mut reader: Reader, workspace: &Value) -> Result<Reader, String> {
    for record in section_pure(workspace, "recurring_todos")? {
        reader = read_recurring_pure(reader, record);
    }
    reader = read_calendar_pure(reader, workspace)?;
    for set in section_pure(workspace, "list_sets")? {
        let set_name = optional_text_pure(set, "name").unwrap_or_else(|| UNTITLED.to_owned());
        for record in section_pure(set, "lists")? {
            match list_pure(&set_name, record, reader.now) {
                Ok((list, warnings)) => {
                    reader.records.lists.lists.push(list);
                    reader.records.warnings.extend(warnings);
                }
                Err(reason) => {
                    reader
                        .records
                        .warnings
                        .push(warning_pure("list", record, &reason));
                }
            }
        }
    }
    Ok(reader)
}

pub fn teuxdeux_records_pure(
    user_id: i32,
    data: &Value,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Records, String> {
    let failed = |reason: String| format!("Failed to parse TeuxDeux data: {reason}");
    if !data.is_object() {
        return Err(failed(messages::NOT_AN_OBJECT.to_owned()));
    }
    let workspaces = section_pure(data, "workspaces").map_err(failed)?;
    if workspaces.is_empty() {
        return Err(messages::NO_WORKSPACES.to_owned());
    }
    let mut reader = Reader {
        records: empty_records_pure(user_id),
        recurring_ids: BTreeMap::new(),
        instances: BTreeSet::new(),
        today,
        now,
    };
    for workspace in workspaces {
        reader = read_workspace_pure(reader, workspace).map_err(failed)?;
    }
    Ok(reader.records)
}
