use async_graphql::{Context, Enum, Object, Result, SimpleObject, Subscription};
use foundation::graphql::{DateTimeScalar, context_caller_pure, context_edit_pure};
use foundation::hub::Hub;
use futures::{Stream, StreamExt};
use std::sync::Arc;

use crate::messages;
use crate::model::{Item, List, ListAction, ListEvent};
use crate::service::ListsService;

pub struct Query;
pub struct Mutation;
pub struct Subscription;

#[derive(SimpleObject)]
pub struct LaterList {
    id: i32,
    list_name: String,
}

#[derive(SimpleObject)]
pub struct LaterListTodo {
    id: i32,
    text: String,
    is_completed: bool,
    completed_at: Option<DateTimeScalar>,
    position: i32,
}

#[derive(SimpleObject)]
pub struct VersionedLaterLists {
    version: i32,
    data: Vec<LaterList>,
}

#[derive(SimpleObject)]
pub struct VersionedLaterListTodos {
    version: i32,
    data: Vec<LaterListTodo>,
}

#[derive(SimpleObject)]
#[graphql(shareable)]
pub struct MessageResult {
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
pub enum LaterListEventType {
    LaterListChanged,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(remote = "ListAction")]
pub enum LaterListAction {
    ListCreated,
    ListUpdated,
    ListDeleted,
    TodosUpdated,
}

#[derive(SimpleObject)]
pub struct LaterListEventData {
    list_id: Option<i32>,
    action: LaterListAction,
}

#[derive(SimpleObject)]
pub struct LaterListEvent {
    #[graphql(name = "type")]
    kind: LaterListEventType,
    version: i32,
    data: LaterListEventData,
    timestamp: DateTimeScalar,
}

fn list_pure(list: List) -> LaterList {
    LaterList {
        id: list.id,
        list_name: list.name,
    }
}

fn item_pure(item: Item) -> LaterListTodo {
    LaterListTodo {
        id: item.id.expect("stored items have ids"),
        text: item.text,
        is_completed: item.is_completed,
        completed_at: item.completed_at.map(DateTimeScalar),
        position: item.position,
    }
}

fn event_pure(event: ListEvent) -> LaterListEvent {
    LaterListEvent {
        kind: LaterListEventType::LaterListChanged,
        version: event.version,
        data: LaterListEventData {
            list_id: event.list_id,
            action: event.action.into(),
        },
        timestamp: DateTimeScalar(event.at),
    }
}

fn message_pure(message: &str) -> MessageResult {
    MessageResult {
        message: message.to_owned(),
    }
}

fn service_pure<'context>(context: &Context<'context>) -> &'context ListsService {
    context.data_unchecked::<Arc<ListsService>>()
}

#[Object]
impl Query {
    async fn later_lists(&self, context: &Context<'_>) -> Result<VersionedLaterLists> {
        let lists = service_pure(context)
            .lists(context_caller_pure(context)?)
            .await?;
        Ok(VersionedLaterLists {
            version: lists.version,
            data: lists.data.into_iter().map(list_pure).collect(),
        })
    }

    async fn later_list_todos(
        &self,
        context: &Context<'_>,
        list_id: i32,
    ) -> Result<VersionedLaterListTodos> {
        let items = service_pure(context)
            .items(context_caller_pure(context)?, list_id)
            .await?;
        Ok(VersionedLaterListTodos {
            version: items.version,
            data: items.data.into_iter().map(item_pure).collect(),
        })
    }
}

#[Object]
impl Mutation {
    async fn create_later_list(
        &self,
        context: &Context<'_>,
        version: i32,
        list_name: String,
    ) -> Result<LaterList> {
        let edit = context_edit_pure(context, version)?;
        Ok(list_pure(
            service_pure(context).create_list(edit, list_name).await?,
        ))
    }

    async fn update_later_list_name(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        list_name: String,
    ) -> Result<LaterList> {
        let edit = context_edit_pure(context, version)?;
        Ok(list_pure(
            service_pure(context)
                .rename_list(edit, id, list_name)
                .await?,
        ))
    }

    async fn delete_later_list(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
    ) -> Result<MessageResult> {
        service_pure(context)
            .delete_list(context_edit_pure(context, version)?, id)
            .await?;
        Ok(message_pure(messages::LIST_DELETED))
    }

    async fn create_later_list_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        text: String,
        position: Option<i32>,
    ) -> Result<LaterListTodo> {
        let edit = context_edit_pure(context, version)?;
        Ok(item_pure(
            service_pure(context)
                .create_item(edit, list_id, text, position)
                .await?,
        ))
    }

    async fn update_later_list_todo_text(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        id: i32,
        text: String,
    ) -> Result<LaterListTodo> {
        let edit = context_edit_pure(context, version)?;
        Ok(item_pure(
            service_pure(context)
                .update_item_text(edit, list_id, id, text)
                .await?,
        ))
    }

    async fn update_later_list_todo_position(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        id: i32,
        position: i32,
    ) -> Result<LaterListTodo> {
        let edit = context_edit_pure(context, version)?;
        let item = service_pure(context)
            .update_item_position(edit, list_id, id, position)
            .await?;
        Ok(item_pure(item))
    }

    async fn complete_later_list_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        id: i32,
    ) -> Result<LaterListTodo> {
        let edit = context_edit_pure(context, version)?;
        Ok(item_pure(
            service_pure(context)
                .set_item_completed(edit, list_id, id, true)
                .await?,
        ))
    }

    async fn uncomplete_later_list_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        id: i32,
    ) -> Result<LaterListTodo> {
        let edit = context_edit_pure(context, version)?;
        Ok(item_pure(
            service_pure(context)
                .set_item_completed(edit, list_id, id, false)
                .await?,
        ))
    }

    async fn delete_later_list_todo(
        &self,
        context: &Context<'_>,
        version: i32,
        list_id: i32,
        id: i32,
    ) -> Result<MessageResult> {
        service_pure(context)
            .delete_item(context_edit_pure(context, version)?, list_id, id)
            .await?;
        Ok(message_pure(messages::ITEM_DELETED))
    }
}

#[Subscription]
impl Subscription {
    async fn later_list_events(
        &self,
        context: &Context<'_>,
    ) -> Result<impl Stream<Item = LaterListEvent> + use<>> {
        let user_id = context_caller_pure(context)?;
        let hub = context.data_unchecked::<Arc<Hub<ListEvent>>>();
        Ok(hub.subscribe(user_id)?.map(event_pure))
    }
}
