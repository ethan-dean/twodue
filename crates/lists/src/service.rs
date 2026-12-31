use foundation::fault::Fault;
use foundation::ports::Clock;
use foundation::text::{ITEM_TEXT, check_text_pure};
use foundation::version::{Edit, Versioned, accept_edit};
use std::sync::Arc;

use crate::items::{
    changed_pure, insert_pure, lists_ordered_pure, numbered_pure, ordered_pure, reorder_pure,
    set_completed_pure,
};
use crate::messages;
use crate::model::{Item, List, ListAction, ListEvent};
use crate::store::{ListsStore, ListsTransaction};

type Transaction<'a> = &'a mut dyn ListsTransaction;

pub struct ListsService {
    pub store: Arc<dyn ListsStore>,
    pub clock: Arc<dyn Clock>,
}

async fn owned_list(transaction: Transaction<'_>, user_id: i32, id: i32) -> Result<List, Fault> {
    match transaction.list(id).await? {
        None => Err(Fault::rejected_pure(messages::LIST_NOT_FOUND)),
        Some(list) if list.user_id != user_id => {
            Err(Fault::rejected_pure(messages::LIST_NOT_OWNED))
        }
        Some(list) => Ok(list),
    }
}

async fn located_items(
    transaction: Transaction<'_>,
    user_id: i32,
    list_id: i32,
    id: i32,
) -> Result<(Vec<Item>, usize), Fault> {
    owned_list(transaction, user_id, list_id).await?;
    match transaction.item(id).await? {
        None => return Err(Fault::rejected_pure(messages::ITEM_NOT_FOUND)),
        Some(item) if item.list_id != list_id => {
            return Err(Fault::rejected_pure(messages::ITEM_NOT_IN_LIST));
        }
        Some(_) => {}
    }
    let items = ordered_pure(transaction.items(vec![list_id]).await?);
    let index = items.iter().position(|item| item.id == Some(id));
    Ok((items, index.expect("a stored item is in its list")))
}

async fn save_changes(
    transaction: Transaction<'_>,
    before: &[Item],
    after: &[Item],
) -> Result<(), Fault> {
    let changed = changed_pure(before, after);
    if changed.is_empty() {
        return Ok(());
    }
    transaction.update_items(changed).await
}

async fn check_name_free(transaction: Transaction<'_>, name: &str) -> Result<(), Fault> {
    if transaction
        .lists()
        .await?
        .iter()
        .any(|list| list.name == name)
    {
        return Err(Fault::rejected_pure(messages::LIST_NAME_TAKEN));
    }
    Ok(())
}

impl ListsService {
    async fn begin(&self, edit: Edit) -> Result<Box<dyn ListsTransaction>, Fault> {
        let mut transaction = self.store.write(edit.user_id).await?;
        accept_edit(transaction.as_mut(), edit).await?;
        Ok(transaction)
    }

    pub(crate) async fn finish(
        &self,
        mut transaction: Box<dyn ListsTransaction>,
        edit: Edit,
        list_id: Option<i32>,
        action: ListAction,
    ) -> Result<(), Fault> {
        assert!(edit.version > 0);
        assert!(list_id.is_none_or(|id| id > 0));
        let event = ListEvent {
            user_id: edit.user_id,
            version: edit.version,
            list_id,
            action,
            at: self.clock.now(),
        };
        transaction.emit(event).await?;
        transaction.commit().await
    }

    pub async fn lists(&self, user_id: i32) -> Result<Versioned<Vec<List>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        Ok(Versioned {
            version: transaction.version().await?,
            data: lists_ordered_pure(transaction.lists().await?),
        })
    }

    pub async fn items(&self, user_id: i32, list_id: i32) -> Result<Versioned<Vec<Item>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        owned_list(transaction.as_mut(), user_id, list_id).await?;
        Ok(Versioned {
            version: transaction.version().await?,
            data: ordered_pure(transaction.items(vec![list_id]).await?),
        })
    }

    pub async fn create_list(&self, edit: Edit, name: String) -> Result<List, Fault> {
        check_text_pure(&name, messages::LIST_NAME)?;
        let mut transaction = self.begin(edit).await?;
        check_name_free(transaction.as_mut(), &name).await?;
        let ids = transaction.insert_lists(vec![name.clone()]).await?;
        assert!(ids.len() == 1);
        self.finish(transaction, edit, Some(ids[0]), ListAction::ListCreated)
            .await?;
        Ok(List {
            id: ids[0],
            user_id: edit.user_id,
            name,
        })
    }

    pub async fn rename_list(&self, edit: Edit, id: i32, name: String) -> Result<List, Fault> {
        check_text_pure(&name, messages::LIST_NAME)?;
        let mut transaction = self.begin(edit).await?;
        let list = owned_list(transaction.as_mut(), edit.user_id, id).await?;
        if list.name != name {
            check_name_free(transaction.as_mut(), &name).await?;
            transaction.rename_list(id, name.clone()).await?;
        }
        self.finish(transaction, edit, Some(id), ListAction::ListUpdated)
            .await?;
        Ok(List { name, ..list })
    }

    pub async fn delete_list(&self, edit: Edit, id: i32) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        owned_list(transaction.as_mut(), edit.user_id, id).await?;
        transaction.delete_list(id).await?;
        self.finish(transaction, edit, Some(id), ListAction::ListDeleted)
            .await
    }

    pub async fn create_item(
        &self,
        edit: Edit,
        list_id: i32,
        text: String,
        position: Option<i32>,
    ) -> Result<Item, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let mut transaction = self.begin(edit).await?;
        owned_list(transaction.as_mut(), edit.user_id, list_id).await?;
        let before = ordered_pure(transaction.items(vec![list_id]).await?);
        let item = Item {
            id: None,
            list_id,
            text,
            position: 0,
            is_completed: false,
            completed_at: None,
        };
        let (after, index) = insert_pure(before.clone(), item, position)?;
        save_changes(transaction.as_mut(), &before, &after).await?;
        let mut item = after[index].clone();
        let ids = transaction.insert_items(vec![item.clone()]).await?;
        item.id = ids.first().copied();
        assert!(item.id.is_some());
        self.finish(transaction, edit, Some(list_id), ListAction::TodosUpdated)
            .await?;
        Ok(item)
    }

    pub async fn update_item_text(
        &self,
        edit: Edit,
        list_id: i32,
        id: i32,
        text: String,
    ) -> Result<Item, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let mut transaction = self.begin(edit).await?;
        let (items, index) = located_items(transaction.as_mut(), edit.user_id, list_id, id).await?;
        let item = Item {
            text,
            ..items[index].clone()
        };
        transaction.update_items(vec![item.clone()]).await?;
        self.finish(transaction, edit, Some(list_id), ListAction::TodosUpdated)
            .await?;
        Ok(item)
    }

    pub async fn update_item_position(
        &self,
        edit: Edit,
        list_id: i32,
        id: i32,
        position: i32,
    ) -> Result<Item, Fault> {
        let mut transaction = self.begin(edit).await?;
        let (before, index) =
            located_items(transaction.as_mut(), edit.user_id, list_id, id).await?;
        let after = reorder_pure(before.clone(), index, position)?;
        self.save_item(transaction, edit, id, &before, &after).await
    }

    pub async fn set_item_completed(
        &self,
        edit: Edit,
        list_id: i32,
        id: i32,
        is_completed: bool,
    ) -> Result<Item, Fault> {
        let mut transaction = self.begin(edit).await?;
        let (before, index) =
            located_items(transaction.as_mut(), edit.user_id, list_id, id).await?;
        let completed_at = is_completed.then(|| self.clock.now());
        let after = set_completed_pure(before.clone(), index, completed_at);
        self.save_item(transaction, edit, id, &before, &after).await
    }

    async fn save_item(
        &self,
        mut transaction: Box<dyn ListsTransaction>,
        edit: Edit,
        id: i32,
        before: &[Item],
        after: &[Item],
    ) -> Result<Item, Fault> {
        assert!(before.len() == after.len());
        save_changes(transaction.as_mut(), before, after).await?;
        let item = after.iter().find(|item| item.id == Some(id));
        let item = item.expect("reordering keeps every item").clone();
        self.finish(
            transaction,
            edit,
            Some(item.list_id),
            ListAction::TodosUpdated,
        )
        .await?;
        Ok(item)
    }

    pub async fn delete_item(&self, edit: Edit, list_id: i32, id: i32) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        let (before, index) =
            located_items(transaction.as_mut(), edit.user_id, list_id, id).await?;
        let mut remaining = before.clone();
        remaining.remove(index);
        transaction.delete_item(id).await?;
        save_changes(transaction.as_mut(), &before, &numbered_pure(remaining)).await?;
        self.finish(transaction, edit, Some(list_id), ListAction::TodosUpdated)
            .await
    }
}
