use async_trait::async_trait;
use chrono::NaiveDate;
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;

use crate::analytics::Range;
use crate::model::{Execution, Routine, RoutineEvent, Schedule, Step, StepCompletion};

#[async_trait]
pub trait RoutinesStore: Send + Sync {
    async fn write(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault>;
    async fn read(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault>;
}

#[async_trait]
pub trait RoutinesTransaction: VersionedTransaction {
    async fn routines(&mut self) -> Result<Vec<Routine>, Fault>;
    async fn routine(&mut self, id: i32) -> Result<Option<Routine>, Fault>;
    async fn insert_routines(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault>;
    async fn rename_routine(&mut self, id: i32, name: String) -> Result<(), Fault>;
    async fn delete_routine(&mut self, id: i32) -> Result<(), Fault>;
    async fn steps(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Step>, Fault>;
    async fn step(&mut self, id: i32) -> Result<Option<Step>, Fault>;
    async fn insert_steps(&mut self, steps: Vec<Step>) -> Result<Vec<i32>, Fault>;
    async fn update_steps(&mut self, steps: Vec<Step>) -> Result<(), Fault>;
    async fn delete_step(&mut self, id: i32) -> Result<(), Fault>;
    async fn schedules(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Schedule>, Fault>;
    async fn delete_schedules(&mut self, routine_id: i32) -> Result<(), Fault>;
    async fn insert_schedules(&mut self, schedules: Vec<Schedule>) -> Result<Vec<i32>, Fault>;
    async fn dismissed(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault>;
    async fn dismiss(&mut self, routine_id: i32, date: NaiveDate) -> Result<(), Fault>;
    async fn completed_on(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault>;
    async fn completed_dates(&mut self, routine_id: i32) -> Result<Vec<NaiveDate>, Fault>;
    async fn execution(&mut self, id: i32) -> Result<Option<Execution>, Fault>;
    async fn active_execution(&mut self, routine_id: i32) -> Result<Option<Execution>, Fault>;
    async fn executions(&mut self, routine_id: i32, range: Range) -> Result<Vec<Execution>, Fault>;
    async fn insert_execution(&mut self, execution: Execution) -> Result<i32, Fault>;
    async fn finish_execution(&mut self, execution: Execution) -> Result<(), Fault>;
    async fn step_completions(
        &mut self,
        execution_ids: Vec<i32>,
    ) -> Result<Vec<StepCompletion>, Fault>;
    async fn insert_step_completions(
        &mut self,
        completions: Vec<StepCompletion>,
    ) -> Result<(), Fault>;
    async fn update_step_completion(&mut self, completion: StepCompletion) -> Result<(), Fault>;
    async fn emit(&mut self, event: RoutineEvent) -> Result<(), Fault>;
    async fn commit(self: Box<Self>) -> Result<(), Fault>;
}
