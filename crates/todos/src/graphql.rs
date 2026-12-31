use async_graphql::{Context, Enum, Object, Result, SimpleObject, Subscription};
use foundation::fault::Fault;
use foundation::graphql::{DateScalar, DateTimeScalar, context_caller_pure, context_edit_pure};
use foundation::hub::Hub;
use futures::{Stream, StreamExt};
use std::sync::Arc;

use crate::messages;
use crate::model::{
    Instance, Todo as TodoRecord, TodoChange, TodoEvent as Change, is_virtual_pure,
};
use crate::service::{TodosService, dates_pure};

pub struct Query;
pub struct Mutation;
pub struct Subscription;

#[derive(SimpleObject)]
#[graphql(complex)]
pub struct User {
    id: i32,
}

#[derive(SimpleObject)]
pub struct Todo {
    id: Option<i32>,
    text: String,
    assigned_date: DateScalar,
    instance_date: DateScalar,
    position: i32,
    recurring_todo_id: Option<i32>,
    is_completed: bool,
    completed_at: Option<DateTimeScalar>,
    is_rolled_over: bool,
    is_virtual: bool,
}

#[derive(SimpleObject)]
pub struct VersionedTodos {
    version: i32,
    data: Vec<Todo>,
}

#[derive(SimpleObject)]
#[graphql(shareable)]
pub struct MessageResult {
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
pub enum TodoEventType {
    TodosChanged,
    RecurringChanged,
}

#[derive(SimpleObject)]
pub struct TodoEventData {
    dates: Vec<DateScalar>,
}

#[derive(SimpleObject)]
pub struct TodoEvent {
    #[graphql(name = "type")]
    kind: TodoEventType,
    version: i32,
    data: TodoEventData,
    timestamp: DateTimeScalar,
}

fn todo_pure(todo: TodoRecord) -> Todo {
    Todo {
        is_virtual: is_virtual_pure(&todo),
        id: todo.id,
        text: todo.text,
        assigned_date: DateScalar(todo.assigned_date),
        instance_date: DateScalar(todo.instance_date),
        position: todo.position,
        recurring_todo_id: todo.recurring_todo_id,
        is_completed: todo.is_completed,
        completed_at: todo.completed_at.map(DateTimeScalar),
        is_rolled_over: todo.is_rolled_over,
    }
}

fn event_pure(change: Change) -> TodoEvent {
    let (kind, dates) = match change.change {
        TodoChange::Todos(dates) => (TodoEventType::TodosChanged, dates),
        TodoChange::Recurring => (TodoEventType::RecurringChanged, Vec::new()),
    };
    let dates = dates.into_iter().map(DateScalar).collect();
    TodoEvent {
        kind,
        version: change.version,
        data: TodoEventData { dates },
        timestamp: DateTimeScalar(change.at),
    }
}

const fn instance_pure(recurring_todo_id: i32, date: DateScalar) -> Instance {
    Instance {
        recurring_todo_id,
        date: date.0,
    }
}

fn service_pure<'context>(context: &Context<'context>) -> &'context TodosService {
    context.data_unchecked::<Arc<TodosService>>()
}

#[async_graphql::ComplexObject]
impl User {
    async fn last_rollover_date(&self, context: &Context<'_>) -> Result<Option<DateTimeScalar>> {
        Ok(service_pure(context)
            .last_rollover(self.id)
            .await?
            .map(DateTimeScalar))
    }
}

#[Object]
impl Query {
    #[graphql(entity)]
    async fn find_user_by_id(&self, id: i32) -> Result<User> {
        if id <= 0 {
            return Err(Fault::internal_pure("a user reference is not positive").into());
        }
        Ok(User { id })
    }

    async fn todos(
        &self,
        context: &Context<'_>,
        date: Option<DateScalar>,
        start_date: Option<DateScalar>,
        end_date: Option<DateScalar>,
    ) -> Result<VersionedTodos> {
        let user_id = context_caller_pure(context)?;
        let day = |scalar: Option<DateScalar>| scalar.map(|scalar| scalar.0);
        let dates = dates_pure(day(date), day(start_date), day(end_date))?;
        let todos = service_pure(context).todos(user_id, dates).await?;
        Ok(VersionedTodos {
            version: todos.version,
            data: todos.data.into_iter().map(todo_pure).collect(),
        })
    }
}

#[Object]
impl Mutation {
    async fn create_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        text: String,
        assigned_date: DateScalar,
        position: Option<i32>,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        let todo = service_pure(context)
            .create(edit, text, assigned_date.0, position)
            .await?;
        Ok(todo_pure(todo))
    }

    async fn update_todo_text(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        text: String,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        Ok(todo_pure(
            service_pure(context).update_text(edit, id, text).await?,
        ))
    }

    async fn update_todo_position(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        position: i32,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        Ok(todo_pure(
            service_pure(context)
                .update_position(edit, id, position)
                .await?,
        ))
    }

    async fn update_todo_assigned_date(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        to_date: DateScalar,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        Ok(todo_pure(
            service_pure(context)
                .update_date(edit, id, to_date.0)
                .await?,
        ))
    }

    async fn complete_todo(&self, context: &Context<'_>, version: i32, id: i32) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        Ok(todo_pure(
            service_pure(context).set_completed(edit, id, true).await?,
        ))
    }

    async fn uncomplete_todo(&self, context: &Context<'_>, version: i32, id: i32) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        Ok(todo_pure(
            service_pure(context).set_completed(edit, id, false).await?,
        ))
    }

    async fn delete_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        delete_all_future: Option<bool>,
    ) -> Result<MessageResult> {
        let edit = context_edit_pure(context, version)?;
        service_pure(context)
            .delete(edit, id, delete_all_future == Some(true))
            .await?;
        Ok(MessageResult {
            message: messages::TODO_DELETED.to_owned(),
        })
    }

    async fn complete_virtual_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        recurring_todo_id: i32,
        instance_date: DateScalar,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        let instance = instance_pure(recurring_todo_id, instance_date);
        Ok(todo_pure(
            service_pure(context)
                .complete_instance(edit, instance)
                .await?,
        ))
    }

    async fn update_virtual_todo_text(
        &self,
        context: &Context<'_>,
        version: i32,
        recurring_todo_id: i32,
        instance_date: DateScalar,
        text: String,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        let instance = instance_pure(recurring_todo_id, instance_date);
        Ok(todo_pure(
            service_pure(context)
                .update_instance_text(edit, instance, text)
                .await?,
        ))
    }

    async fn update_virtual_todo_position(
        &self,
        context: &Context<'_>,
        version: i32,
        recurring_todo_id: i32,
        instance_date: DateScalar,
        position: i32,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        let instance = instance_pure(recurring_todo_id, instance_date);
        let todo = service_pure(context)
            .update_instance_position(edit, instance, position)
            .await?;
        Ok(todo_pure(todo))
    }

    async fn update_virtual_todo_assigned_date(
        &self,
        context: &Context<'_>,
        version: i32,
        recurring_todo_id: i32,
        instance_date: DateScalar,
        to_date: DateScalar,
    ) -> Result<Todo> {
        let edit = context_edit_pure(context, version)?;
        let instance = instance_pure(recurring_todo_id, instance_date);
        let todo = service_pure(context)
            .update_instance_date(edit, instance, to_date.0)
            .await?;
        Ok(todo_pure(todo))
    }

    async fn delete_virtual_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        recurring_todo_id: i32,
        instance_date: DateScalar,
        delete_all_future: Option<bool>,
    ) -> Result<MessageResult> {
        let edit = context_edit_pure(context, version)?;
        let instance = instance_pure(recurring_todo_id, instance_date);
        let all_future = delete_all_future == Some(true);
        service_pure(context)
            .delete_instance(edit, instance, all_future)
            .await?;
        Ok(MessageResult {
            message: messages::VIRTUAL_TODO_DELETED.to_owned(),
        })
    }
}

#[Subscription]
impl Subscription {
    async fn todo_events(
        &self,
        context: &Context<'_>,
    ) -> Result<impl Stream<Item = TodoEvent> + use<>> {
        let user_id = context_caller_pure(context)?;
        let hub = context.data_unchecked::<Arc<Hub<Change>>>();
        Ok(hub.subscribe(user_id)?.map(event_pure))
    }
}
