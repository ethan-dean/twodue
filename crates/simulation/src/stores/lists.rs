use async_trait::async_trait;
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;
use lists::model::{Item, List, ListEvent};
use lists::store::{ListsStore, ListsTransaction};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::engine::database::{SimulatedDatabase, SimulatedTransaction, Tables};

#[derive(Clone, Default)]
pub struct ListsTables {
    pub lists: BTreeMap<i32, List>,
    pub items: BTreeMap<i32, Item>,
    pub versions: BTreeMap<i32, i32>,
}

impl Tables for ListsTables {
    fn check(&self) {
        let mut names = BTreeSet::new();
        assert!(
            self.lists
                .values()
                .all(|list| names.insert((list.user_id, &list.name)))
        );
        let mut positions = BTreeMap::<i32, Vec<i32>>::new();
        for item in self.items.values() {
            assert!(self.lists.contains_key(&item.list_id));
            positions
                .entry(item.list_id)
                .or_default()
                .push(item.position);
        }
        for positions in positions.values_mut() {
            positions.sort_unstable();
            assert!(positions.iter().copied().eq((1..).take(positions.len())));
        }
    }
}

pub struct SimulatedLists(pub Arc<SimulatedDatabase<ListsTables>>);

struct UserTransaction {
    data: SimulatedTransaction<ListsTables>,
    user_id: i32,
}

#[async_trait]
impl ListsStore for SimulatedLists {
    async fn write(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault> {
        let data = self.0.begin(Some(i64::from(user_id))).await?;
        Ok(Box::new(UserTransaction { data, user_id }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault> {
        Ok(Box::new(UserTransaction {
            data: self.0.begin(None).await?,
            user_id,
        }))
    }
}

#[async_trait]
impl VersionedTransaction for UserTransaction {
    async fn version(&mut self) -> Result<i32, Fault> {
        let user_id = self.user_id;
        let query = |tables: &ListsTables| tables.versions.get(&user_id).copied().unwrap_or(0);
        self.data.read(query).await
    }

    async fn set_version(&mut self, version: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut ListsTables| {
            let previous = tables.versions.insert(user_id, version).unwrap_or(0);
            assert!(version == previous + 1);
        };
        self.data.write(change).await
    }
}

#[async_trait]
impl ListsTransaction for UserTransaction {
    async fn lists(&mut self) -> Result<Vec<List>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &ListsTables| {
            tables
                .lists
                .values()
                .filter(|list| list.user_id == user_id)
                .cloned()
                .collect()
        };
        self.data.read(query).await
    }

    async fn list(&mut self, id: i32) -> Result<Option<List>, Fault> {
        self.data
            .read(|tables| tables.lists.get(&id).cloned())
            .await
    }

    async fn insert_lists(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(names.len());
        let lists: Vec<List> = ids
            .iter()
            .zip(names)
            .map(|(id, name)| List {
                id: *id,
                user_id,
                name,
            })
            .collect();
        let change = move |tables: &mut ListsTables| {
            tables
                .lists
                .extend(lists.iter().map(|list| (list.id, list.clone())));
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn rename_list(&mut self, id: i32, name: String) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut ListsTables| {
            let list = tables.lists.get_mut(&id).expect("it exists");
            assert!(list.user_id == user_id);
            list.name.clone_from(&name);
        };
        self.data.write(change).await
    }

    async fn delete_list(&mut self, id: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut ListsTables| {
            let list = tables.lists.remove(&id).expect("it exists");
            assert!(list.user_id == user_id);
            tables.items.retain(|_, item| item.list_id != id);
        };
        self.data.write(change).await
    }

    async fn items(&mut self, list_ids: Vec<i32>) -> Result<Vec<Item>, Fault> {
        let query = |tables: &ListsTables| {
            let items = tables.items.values();
            items
                .filter(|item| list_ids.contains(&item.list_id))
                .cloned()
                .collect()
        };
        self.data.read(query).await
    }

    async fn item(&mut self, id: i32) -> Result<Option<Item>, Fault> {
        self.data
            .read(|tables| tables.items.get(&id).cloned())
            .await
    }

    async fn insert_items(&mut self, items: Vec<Item>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(items.len());
        let rows = ids.iter().zip(items).map(|(id, item)| {
            (
                *id,
                Item {
                    id: Some(*id),
                    ..item
                },
            )
        });
        let rows: Vec<(i32, Item)> = rows.collect();
        let change = move |tables: &mut ListsTables| {
            assert!(
                rows.iter()
                    .all(|(_, item)| tables.lists[&item.list_id].user_id == user_id)
            );
            tables.items.extend(rows.iter().cloned());
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn update_items(&mut self, items: Vec<Item>) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut ListsTables| {
            for item in &items {
                assert!(tables.lists[&item.list_id].user_id == user_id);
                let id = item.id.expect("updated items have ids");
                let stored = tables.items.insert(id, item.clone()).expect("it exists");
                assert!(stored.list_id == item.list_id);
            }
        };
        self.data.write(change).await
    }

    async fn delete_item(&mut self, id: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut ListsTables| {
            let item = tables.items.remove(&id).expect("it exists");
            assert!(tables.lists[&item.list_id].user_id == user_id);
        };
        self.data.write(change).await
    }

    async fn emit(&mut self, event: ListEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).expect("events serialize");
        self.data.append(event.user_id, payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.data.commit().await
    }
}
