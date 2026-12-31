use chrono::{DateTime, Utc};
use contracts::remote::{Transfer, status_pure};
use contracts::wire::todos_transfer_server::TodosTransfer;
use contracts::wire::{
    ImportReply, RecurringRecord, SkipRecord, TodoRecord, TodosData, UserRequest,
};
use foundation::fault::Fault;
use foundation::graphql::{format_instant_pure, parse_date_pure};
use foundation::version::{Edit, raise_version};
use std::collections::BTreeMap;
use std::sync::Arc;
use tonic::{Request, Response, Status};

use crate::day::{changed_pure, numbered_pure, sorted_pure};
use crate::model::{
    Instance, Recurring, Todo, TodoChange, recurrence_from_name_pure, recurrence_name_pure,
};
use crate::service::TodosService;
use crate::store::NewRecurring;

fn date_pure(text: &str) -> Result<chrono::NaiveDate, Fault> {
    parse_date_pure(text).ok_or_else(|| Fault::internal_pure("an imported date is invalid"))
}

fn instant_pure(text: &str) -> Result<DateTime<Utc>, Fault> {
    let parsed = DateTime::parse_from_rfc3339(text).map_err(Fault::internal_pure)?;
    Ok(parsed.with_timezone(&Utc))
}

fn new_recurring_pure(record: &RecurringRecord) -> Result<NewRecurring, Fault> {
    let recurrence = recurrence_from_name_pure(&record.recurrence_type)
        .ok_or_else(|| Fault::internal_pure("an imported recurrence is invalid"))?;
    Ok(NewRecurring {
        text: record.text.clone(),
        recurrence,
        start_date: date_pure(&record.start_date)?,
        end_date: record.end_date.as_deref().map(date_pure).transpose()?,
    })
}

type RecurringIds = BTreeMap<i32, i32>;

fn known_id_pure(ids: &RecurringIds, id: i32) -> Result<i32, Fault> {
    ids.get(&id)
        .copied()
        .ok_or_else(|| Fault::internal_pure("an imported reference is invalid"))
}

fn new_todo_pure(record: &TodoRecord, ids: &RecurringIds) -> Result<Todo, Fault> {
    Ok(Todo {
        id: None,
        text: record.text.clone(),
        assigned_date: date_pure(&record.assigned_date)?,
        instance_date: date_pure(&record.instance_date)?,
        position: record.position,
        recurring_todo_id: record
            .recurring_id
            .map(|id| known_id_pure(ids, id))
            .transpose()?,
        completed_at: record
            .completed_at
            .as_deref()
            .map(instant_pure)
            .transpose()?,
        is_completed: record.is_completed,
        is_rolled_over: record.is_rolled_over,
    })
}

fn merged_pure(existing: &[Todo], imported: Vec<Todo>) -> Vec<Todo> {
    let mut days: BTreeMap<chrono::NaiveDate, Vec<Todo>> = BTreeMap::new();
    for todo in sorted_pure(existing.to_vec()) {
        days.entry(todo.assigned_date).or_default().push(todo);
    }
    for todo in sorted_import_pure(imported) {
        days.entry(todo.assigned_date).or_default().push(todo);
    }
    days.into_values()
        .flat_map(|mut day| {
            day.sort_by_key(|todo| todo.is_completed);
            numbered_pure(day)
        })
        .collect()
}

fn sorted_import_pure(mut todos: Vec<Todo>) -> Vec<Todo> {
    todos.sort_by_key(|todo| todo.position);
    todos
}

fn recurring_record_pure(recurring: Recurring) -> RecurringRecord {
    RecurringRecord {
        id: recurring.id,
        text: recurring.text,
        recurrence_type: recurrence_name_pure(recurring.recurrence).to_owned(),
        start_date: recurring.start_date.to_string(),
        end_date: recurring.end_date.map(|date| date.to_string()),
    }
}

fn todo_record_pure(todo: Todo) -> TodoRecord {
    TodoRecord {
        id: todo.id.expect("stored todos have ids"),
        text: todo.text,
        assigned_date: todo.assigned_date.to_string(),
        instance_date: todo.instance_date.to_string(),
        position: todo.position,
        recurring_id: todo.recurring_todo_id,
        is_completed: todo.is_completed,
        completed_at: todo.completed_at.map(format_instant_pure),
        is_rolled_over: todo.is_rolled_over,
    }
}

#[async_trait::async_trait]
impl Transfer<TodosData> for TodosService {
    async fn export(&self, user_id: i32) -> Result<TodosData, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let recurring = transaction.recurring_all().await?;
        let skips = transaction.skips_all().await?;
        let todos = transaction.todos_all().await?;
        let skip = |skip: Instance| SkipRecord {
            recurring_id: skip.recurring_todo_id,
            date: skip.date.to_string(),
        };
        Ok(TodosData {
            user_id,
            recurring: recurring.into_iter().map(recurring_record_pure).collect(),
            skips: skips.into_iter().map(skip).collect(),
            todos: todos.into_iter().map(todo_record_pure).collect(),
        })
    }

    async fn import(&self, records: TodosData) -> Result<(), Fault> {
        if records.recurring.is_empty() && records.todos.is_empty() {
            return Ok(());
        }
        let mut transaction = self.store.write(records.user_id).await?;
        let recurring: Result<Vec<NewRecurring>, Fault> =
            records.recurring.iter().map(new_recurring_pure).collect();
        let recurring = recurring?;
        let mut ids = RecurringIds::new();
        if !recurring.is_empty() {
            let created = transaction.insert_recurring(recurring).await?;
            ids.extend(
                records
                    .recurring
                    .iter()
                    .map(|record| record.id)
                    .zip(created),
            );
        }
        let skips: Result<Vec<Instance>, Fault> = records
            .skips
            .iter()
            .map(|skip| {
                let recurring_todo_id = known_id_pure(&ids, skip.recurring_id)?;
                Ok(Instance {
                    recurring_todo_id,
                    date: date_pure(&skip.date)?,
                })
            })
            .collect();
        let skips = skips?;
        if !skips.is_empty() {
            transaction.insert_skips(skips).await?;
        }
        let imported: Result<Vec<Todo>, Fault> = records
            .todos
            .iter()
            .map(|record| new_todo_pure(record, &ids))
            .collect();
        let imported = imported?;
        let mut dates: Vec<chrono::NaiveDate> =
            imported.iter().map(|todo| todo.assigned_date).collect();
        dates.sort_unstable();
        dates.dedup();
        let existing = transaction.todos_on(&dates).await?;
        let changed = changed_pure(&existing, &merged_pure(&existing, imported));
        let (created, updated): (Vec<Todo>, Vec<Todo>) =
            changed.into_iter().partition(|todo| todo.id.is_none());
        if !updated.is_empty() {
            transaction.update_todos(updated).await?;
        }
        if !created.is_empty() {
            transaction.insert_todos(created).await?;
        }
        let version = raise_version(transaction.as_mut()).await?;
        let edit = Edit {
            user_id: records.user_id,
            version,
        };
        self.finish(transaction, edit, TodoChange::Recurring).await
    }
}

pub struct TransferServer {
    pub service: Arc<TodosService>,
}

#[tonic::async_trait]
impl TodosTransfer for TransferServer {
    async fn export(&self, request: Request<UserRequest>) -> Result<Response<TodosData>, Status> {
        let records = self.service.export(request.into_inner().user_id).await;
        records.map(Response::new).map_err(status_pure)
    }

    async fn import(&self, request: Request<TodosData>) -> Result<Response<ImportReply>, Status> {
        let result = self.service.import(request.into_inner()).await;
        result
            .map(|()| Response::new(ImportReply {}))
            .map_err(status_pure)
    }
}
