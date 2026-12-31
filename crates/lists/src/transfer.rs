use chrono::{DateTime, Utc};
use contracts::remote::{Transfer, status_pure};
use contracts::wire::lists_transfer_server::ListsTransfer;
use contracts::wire::{ImportReply, ListItemRecord, ListRecord, ListsData, UserRequest};
use foundation::fault::Fault;
use foundation::graphql::format_instant_pure;
use foundation::text::unique_names_pure;
use foundation::version::{Edit, raise_version};
use std::sync::Arc;
use tonic::{Request, Response, Status};

use crate::items::{lists_ordered_pure, numbered_pure, ordered_pure};
use crate::messages::LIST_NAME;
use crate::model::{Item, ListAction};
use crate::service::ListsService;

fn instant_pure(text: &str) -> Result<DateTime<Utc>, Fault> {
    let parsed = DateTime::parse_from_rfc3339(text).map_err(Fault::internal_pure)?;
    Ok(parsed.with_timezone(&Utc))
}

fn items_pure(list_id: i32, records: Vec<ListItemRecord>) -> Result<Vec<Item>, Fault> {
    let items: Result<Vec<Item>, Fault> = records
        .into_iter()
        .map(|record| {
            Ok(Item {
                id: None,
                list_id,
                completed_at: record
                    .completed_at
                    .as_deref()
                    .map(instant_pure)
                    .transpose()?,
                text: record.text,
                position: record.position,
                is_completed: record.is_completed,
            })
        })
        .collect();
    Ok(numbered_pure(ordered_pure(items?)))
}

fn item_record_pure(item: Item) -> ListItemRecord {
    ListItemRecord {
        id: item.id.expect("stored items have ids"),
        text: item.text,
        is_completed: item.is_completed,
        completed_at: item.completed_at.map(format_instant_pure),
        position: item.position,
    }
}

#[async_trait::async_trait]
impl Transfer<ListsData> for ListsService {
    async fn export(&self, user_id: i32) -> Result<ListsData, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let lists = lists_ordered_pure(transaction.lists().await?);
        let items = transaction
            .items(lists.iter().map(|list| list.id).collect())
            .await?;
        let mut groups = std::collections::BTreeMap::<i32, Vec<ListItemRecord>>::new();
        for item in ordered_pure(items) {
            groups
                .entry(item.list_id)
                .or_default()
                .push(item_record_pure(item));
        }
        let record = |list: crate::model::List| ListRecord {
            id: list.id,
            name: list.name,
            items: groups.remove(&list.id).unwrap_or_default(),
        };
        Ok(ListsData {
            user_id,
            lists: lists.into_iter().map(record).collect(),
        })
    }

    async fn import(&self, records: ListsData) -> Result<(), Fault> {
        if records.lists.is_empty() {
            return Ok(());
        }
        let mut transaction = self.store.write(records.user_id).await?;
        let taken = transaction
            .lists()
            .await?
            .into_iter()
            .map(|list| list.name)
            .collect();
        let names: Vec<&str> = records
            .lists
            .iter()
            .map(|list| list.name.as_str())
            .collect();
        let names = unique_names_pure(&names, taken, LIST_NAME.characters_max);
        let ids = transaction.insert_lists(names).await?;
        assert!(ids.len() == records.lists.len());
        let mut items = Vec::new();
        for (id, list) in ids.into_iter().zip(records.lists) {
            items.extend(items_pure(id, list.items)?);
        }
        if !items.is_empty() {
            transaction.insert_items(items).await?;
        }
        let version = raise_version(transaction.as_mut()).await?;
        let edit = Edit {
            user_id: records.user_id,
            version,
        };
        self.finish(transaction, edit, None, ListAction::ListCreated)
            .await
    }
}

pub struct TransferServer {
    pub service: Arc<ListsService>,
}

#[tonic::async_trait]
impl ListsTransfer for TransferServer {
    async fn export(&self, request: Request<UserRequest>) -> Result<Response<ListsData>, Status> {
        let records = self.service.export(request.into_inner().user_id).await;
        records.map(Response::new).map_err(status_pure)
    }

    async fn import(&self, request: Request<ListsData>) -> Result<Response<ImportReply>, Status> {
        let result = self.service.import(request.into_inner()).await;
        result
            .map(|()| Response::new(ImportReply {}))
            .map_err(status_pure)
    }
}
