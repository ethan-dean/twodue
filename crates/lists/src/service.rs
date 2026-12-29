use foundation::fault::Fault;
use foundation::ports::Clock;
use foundation::text::{ITEM_TEXT, check_text_pure};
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
    async fn finish(
        &self,
        mut transaction: Box<dyn ListsTransaction>,
        user_id: i32,
        list_id: i32,
        action: ListAction,
    ) -> Result<(), Fault> {
        assert!(user_id > 0);
        assert!(list_id > 0);
        let event = ListEvent {
            user_id,
            list_id,
            action,
            at: self.clock.now(),
        };
        transaction.emit(event).await?;
        transaction.commit().await
    }

    pub async fn lists(&self, user_id: i32) -> Result<Vec<List>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        Ok(lists_ordered_pure(transaction.lists().await?))
    }

    pub async fn items(&self, user_id: i32, list_id: i32) -> Result<Vec<Item>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        owned_list(transaction.as_mut(), user_id, list_id).await?;
        Ok(ordered_pure(transaction.items(vec![list_id]).await?))
    }

    pub async fn create_list(&self, user_id: i32, name: String) -> Result<List, Fault> {
        check_text_pure(&name, messages::LIST_NAME)?;
        let mut transaction = self.store.write(user_id).await?;
        check_name_free(transaction.as_mut(), &name).await?;
        let ids = transaction.insert_lists(vec![name.clone()]).await?;
        assert!(ids.len() == 1);
        self.finish(transaction, user_id, ids[0], ListAction::ListCreated)
            .await?;
        Ok(List {
            id: ids[0],
            user_id,
            name,
        })
    }

    pub async fn rename_list(&self, user_id: i32, id: i32, name: String) -> Result<List, Fault> {
        check_text_pure(&name, messages::LIST_NAME)?;
        let mut transaction = self.store.write(user_id).await?;
        let list = owned_list(transaction.as_mut(), user_id, id).await?;
        if list.name != name {
            check_name_free(transaction.as_mut(), &name).await?;
            transaction.rename_list(id, name.clone()).await?;
        }
        self.finish(transaction, user_id, id, ListAction::ListUpdated)
            .await?;
        Ok(List { name, ..list })
    }

    pub async fn delete_list(&self, user_id: i32, id: i32) -> Result<(), Fault> {
        let mut transaction = self.store.write(user_id).await?;
        owned_list(transaction.as_mut(), user_id, id).await?;
        transaction.delete_list(id).await?;
        self.finish(transaction, user_id, id, ListAction::ListDeleted)
            .await
    }

    pub async fn create_item(
        &self,
        user_id: i32,
        list_id: i32,
        text: String,
        position: Option<i32>,
    ) -> Result<Item, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let mut transaction = self.store.write(user_id).await?;
        owned_list(transaction.as_mut(), user_id, list_id).await?;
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
        self.finish(transaction, user_id, list_id, ListAction::TodosUpdated)
            .await?;
        Ok(item)
    }

    pub async fn update_item_text(
        &self,
        user_id: i32,
        list_id: i32,
        id: i32,
        text: String,
    ) -> Result<Item, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let mut transaction = self.store.write(user_id).await?;
        let (items, index) = located_items(transaction.as_mut(), user_id, list_id, id).await?;
        let item = Item {
            text,
            ..items[index].clone()
        };
        transaction.update_items(vec![item.clone()]).await?;
        self.finish(transaction, user_id, list_id, ListAction::TodosUpdated)
            .await?;
        Ok(item)
    }

    pub async fn update_item_position(
        &self,
        user_id: i32,
        list_id: i32,
        id: i32,
        position: i32,
    ) -> Result<Item, Fault> {
        let mut transaction = self.store.write(user_id).await?;
        let (before, index) = located_items(transaction.as_mut(), user_id, list_id, id).await?;
        let after = reorder_pure(before.clone(), index, position)?;
        self.save_item(transaction, user_id, id, &before, &after)
            .await
    }

    pub async fn set_item_completed(
        &self,
        user_id: i32,
        list_id: i32,
        id: i32,
        is_completed: bool,
    ) -> Result<Item, Fault> {
        let mut transaction = self.store.write(user_id).await?;
        let (before, index) = located_items(transaction.as_mut(), user_id, list_id, id).await?;
        let completed_at = is_completed.then(|| self.clock.now());
        let after = set_completed_pure(before.clone(), index, completed_at);
        self.save_item(transaction, user_id, id, &before, &after)
            .await
    }

    async fn save_item(
        &self,
        mut transaction: Box<dyn ListsTransaction>,
        user_id: i32,
        id: i32,
        before: &[Item],
        after: &[Item],
    ) -> Result<Item, Fault> {
        assert!(before.len() == after.len());
        save_changes(transaction.as_mut(), before, after).await?;
        let item = after.iter().find(|item| item.id == Some(id));
        let item = item.expect("reordering keeps every item").clone();
        self.finish(transaction, user_id, item.list_id, ListAction::TodosUpdated)
            .await?;
        Ok(item)
    }

    pub async fn delete_item(&self, user_id: i32, list_id: i32, id: i32) -> Result<(), Fault> {
        let mut transaction = self.store.write(user_id).await?;
        let (before, index) = located_items(transaction.as_mut(), user_id, list_id, id).await?;
        let mut remaining = before.clone();
        remaining.remove(index);
        transaction.delete_item(id).await?;
        save_changes(transaction.as_mut(), &before, &numbered_pure(remaining)).await?;
        self.finish(transaction, user_id, list_id, ListAction::TodosUpdated)
            .await
    }
}
