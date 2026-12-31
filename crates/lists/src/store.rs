use async_trait::async_trait;
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;

use crate::model::{Item, List, ListEvent};

#[async_trait]
pub trait ListsStore: Send + Sync {
    async fn write(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault>;
    async fn read(&self, user_id: i32) -> Result<Box<dyn ListsTransaction>, Fault>;
}

#[async_trait]
pub trait ListsTransaction: VersionedTransaction {
    async fn lists(&mut self) -> Result<Vec<List>, Fault>;
    async fn list(&mut self, id: i32) -> Result<Option<List>, Fault>;
    async fn insert_lists(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault>;
    async fn rename_list(&mut self, id: i32, name: String) -> Result<(), Fault>;
    async fn delete_list(&mut self, id: i32) -> Result<(), Fault>;
    async fn items(&mut self, list_ids: Vec<i32>) -> Result<Vec<Item>, Fault>;
    async fn item(&mut self, id: i32) -> Result<Option<Item>, Fault>;
    async fn insert_items(&mut self, items: Vec<Item>) -> Result<Vec<i32>, Fault>;
    async fn update_items(&mut self, items: Vec<Item>) -> Result<(), Fault>;
    async fn delete_item(&mut self, id: i32) -> Result<(), Fault>;
    async fn emit(&mut self, event: ListEvent) -> Result<(), Fault>;
    async fn commit(self: Box<Self>) -> Result<(), Fault>;
}
