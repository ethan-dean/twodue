use async_trait::async_trait;
use chrono::NaiveDate;
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;

use crate::model::{Instance, Recurring, Rollover, Todo, TodoEvent};

pub struct Owned<Record> {
    pub user_id: i32,
    pub record: Record,
}

pub struct NewRecurring {
    pub text: String,
    pub recurrence: crate::model::RecurrenceType,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
}

#[async_trait]
pub trait TodosStore: Send + Sync {
    async fn write(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault>;
    async fn read(&self, user_id: i32) -> Result<Box<dyn TodosTransaction>, Fault>;
}

#[async_trait]
pub trait TodosTransaction: VersionedTransaction {
    async fn todo(&mut self, id: i32) -> Result<Option<Owned<Todo>>, Fault>;
    async fn todos_on(&mut self, dates: &[NaiveDate]) -> Result<Vec<Todo>, Fault>;
    async fn todos_between(&mut self, start: NaiveDate, end: NaiveDate)
    -> Result<Vec<Todo>, Fault>;
    async fn unfinished_dates_before(&mut self, date: NaiveDate) -> Result<Vec<NaiveDate>, Fault>;
    async fn todos_all(&mut self) -> Result<Vec<Todo>, Fault>;
    async fn todo_instance(&mut self, instance: Instance) -> Result<Option<Todo>, Fault>;
    async fn unfinished_instances_from(&mut self, instance: Instance) -> Result<Vec<Todo>, Fault>;
    async fn instances_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault>;
    async fn recurring(&mut self, id: i32) -> Result<Option<Owned<Recurring>>, Fault>;
    async fn recurring_active_from(&mut self, date: NaiveDate) -> Result<Vec<Recurring>, Fault>;
    async fn recurring_all(&mut self) -> Result<Vec<Recurring>, Fault>;
    async fn skips_between(
        &mut self,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Instance>, Fault>;
    async fn skips_all(&mut self) -> Result<Vec<Instance>, Fault>;
    async fn rollover(&mut self) -> Result<Option<Rollover>, Fault>;
    async fn insert_recurring(&mut self, items: Vec<NewRecurring>) -> Result<Vec<i32>, Fault>;
    async fn end_recurring(&mut self, id: i32, end_date: NaiveDate) -> Result<(), Fault>;
    async fn insert_skips(&mut self, skips: Vec<Instance>) -> Result<(), Fault>;
    async fn insert_todos(&mut self, todos: Vec<Todo>) -> Result<Vec<i32>, Fault>;
    async fn update_todos(&mut self, todos: Vec<Todo>) -> Result<(), Fault>;
    async fn delete_todos(&mut self, ids: Vec<i32>) -> Result<(), Fault>;
    async fn set_rollover(&mut self, rollover: Rollover) -> Result<(), Fault>;
    async fn emit(&mut self, event: TodoEvent) -> Result<(), Fault>;
    async fn commit(self: Box<Self>) -> Result<(), Fault>;
}
