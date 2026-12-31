use async_trait::async_trait;
use chrono::{Days, NaiveDate};
use foundation::fault::Fault;
use foundation::version::VersionedTransaction;
use routines::analytics::Range;
use routines::model::{
    Execution, ExecutionStatus, Routine, RoutineEvent, Schedule, Step, StepCompletion,
};
use routines::store::{RoutinesStore, RoutinesTransaction};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::engine::database::{SimulatedDatabase, SimulatedTransaction, Tables};

#[derive(Clone, Default)]
pub struct RoutinesTables {
    pub routines: BTreeMap<i32, Routine>,
    pub steps: BTreeMap<i32, Step>,
    pub schedules: BTreeMap<i32, Schedule>,
    pub executions: BTreeMap<i32, Execution>,
    pub completions: BTreeMap<i32, StepCompletion>,
    pub dismissals: BTreeSet<(i32, NaiveDate)>,
    pub versions: BTreeMap<i32, i32>,
}

impl Tables for RoutinesTables {
    fn check(&self) {
        let mut names = BTreeSet::new();
        assert!(
            self.routines
                .values()
                .all(|item| names.insert((item.user_id, &item.name)))
        );
        let mut positions = BTreeMap::<i32, Vec<i32>>::new();
        for step in self.steps.values() {
            assert!(self.routines.contains_key(&step.routine_id));
            positions
                .entry(step.routine_id)
                .or_default()
                .push(step.position);
        }
        for positions in positions.values_mut() {
            positions.sort_unstable();
            assert!(positions.iter().copied().eq((1..).take(positions.len())));
        }
        let mut active = BTreeSet::new();
        for execution in self.executions.values() {
            let is_active = execution.status == ExecutionStatus::InProgress;
            assert!(is_active == execution.completed_at.is_none());
            assert!(!is_active || active.insert(execution.routine_id));
        }
        let mut days = BTreeSet::new();
        let mut schedules = self.schedules.values();
        assert!(schedules.all(|item| days.insert((item.routine_id, item.day_of_week))));
        let mut pairs = BTreeSet::new();
        for completion in self.completions.values() {
            let execution = &self.executions[&completion.execution_id];
            assert!(self.steps[&completion.step_id].routine_id == execution.routine_id);
            assert!(pairs.insert((completion.execution_id, completion.step_id)));
        }
    }
}

impl RoutinesTables {
    fn check_owner(&self, user_id: i32, routine_id: i32) {
        assert!(self.routines[&routine_id].user_id == user_id);
    }

    fn remove_step(&mut self, id: i32) -> Step {
        self.completions
            .retain(|_, completion| completion.step_id != id);
        self.steps.remove(&id).expect("it exists")
    }

    fn remove_routine(&mut self, id: i32) {
        self.routines.remove(&id).expect("it exists");
        self.steps.retain(|_, step| step.routine_id != id);
        self.schedules
            .retain(|_, schedule| schedule.routine_id != id);
        self.executions
            .retain(|_, execution| execution.routine_id != id);
        self.dismissals.retain(|(routine_id, _)| *routine_id != id);
        let executions = &self.executions;
        self.completions
            .retain(|_, item| executions.contains_key(&item.execution_id));
    }
}

pub struct SimulatedRoutines(pub Arc<SimulatedDatabase<RoutinesTables>>);

struct UserTransaction {
    data: SimulatedTransaction<RoutinesTables>,
    user_id: i32,
}

#[async_trait]
impl RoutinesStore for SimulatedRoutines {
    async fn write(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault> {
        let data = self.0.begin(Some(i64::from(user_id))).await?;
        Ok(Box::new(UserTransaction { data, user_id }))
    }

    async fn read(&self, user_id: i32) -> Result<Box<dyn RoutinesTransaction>, Fault> {
        Ok(Box::new(UserTransaction {
            data: self.0.begin(None).await?,
            user_id,
        }))
    }
}

impl UserTransaction {
    async fn executions_where(
        &mut self,
        keep: impl Fn(&Execution) -> bool + Send + Sync,
    ) -> Result<Vec<Execution>, Fault> {
        let query = |tables: &RoutinesTables| {
            tables
                .executions
                .values()
                .filter(|execution| keep(execution))
                .copied()
                .collect()
        };
        self.data.read(query).await
    }
}

#[async_trait]
impl VersionedTransaction for UserTransaction {
    async fn version(&mut self) -> Result<i32, Fault> {
        let user_id = self.user_id;
        let query = |tables: &RoutinesTables| tables.versions.get(&user_id).copied().unwrap_or(0);
        self.data.read(query).await
    }

    async fn set_version(&mut self, version: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            let previous = tables.versions.insert(user_id, version).unwrap_or(0);
            assert!(version == previous + 1);
        };
        self.data.write(change).await
    }
}

#[async_trait]
impl RoutinesTransaction for UserTransaction {
    async fn routines(&mut self) -> Result<Vec<Routine>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &RoutinesTables| {
            tables
                .routines
                .values()
                .filter(|item| item.user_id == user_id)
                .cloned()
                .collect()
        };
        self.data.read(query).await
    }

    async fn routine(&mut self, id: i32) -> Result<Option<Routine>, Fault> {
        self.data
            .read(|tables| tables.routines.get(&id).cloned())
            .await
    }

    async fn insert_routines(&mut self, names: Vec<String>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(names.len());
        let rows: Vec<Routine> = ids
            .iter()
            .zip(names)
            .map(|(id, name)| Routine {
                id: *id,
                user_id,
                name,
            })
            .collect();
        let change = move |tables: &mut RoutinesTables| {
            tables
                .routines
                .extend(rows.iter().map(|item| (item.id, item.clone())));
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn rename_routine(&mut self, id: i32, name: String) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, id);
            tables
                .routines
                .get_mut(&id)
                .expect("it exists")
                .name
                .clone_from(&name);
        };
        self.data.write(change).await
    }

    async fn delete_routine(&mut self, id: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, id);
            tables.remove_routine(id);
        };
        self.data.write(change).await
    }

    async fn steps(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Step>, Fault> {
        let query = |tables: &RoutinesTables| {
            let steps = tables.steps.values();
            steps
                .filter(|step| routine_ids.contains(&step.routine_id))
                .cloned()
                .collect()
        };
        self.data.read(query).await
    }

    async fn step(&mut self, id: i32) -> Result<Option<Step>, Fault> {
        self.data
            .read(|tables| tables.steps.get(&id).cloned())
            .await
    }

    async fn insert_steps(&mut self, steps: Vec<Step>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(steps.len());
        let rows = ids.iter().zip(steps).map(|(id, step)| {
            (
                *id,
                Step {
                    id: Some(*id),
                    ..step
                },
            )
        });
        let rows: Vec<(i32, Step)> = rows.collect();
        let change = move |tables: &mut RoutinesTables| {
            rows.iter()
                .for_each(|(_, step)| tables.check_owner(user_id, step.routine_id));
            tables.steps.extend(rows.iter().cloned());
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn update_steps(&mut self, steps: Vec<Step>) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            for step in &steps {
                tables.check_owner(user_id, step.routine_id);
                let id = step.id.expect("updated steps have ids");
                let stored = tables.steps.insert(id, step.clone()).expect("it exists");
                assert!(stored.routine_id == step.routine_id);
            }
        };
        self.data.write(change).await
    }

    async fn delete_step(&mut self, id: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            let step = tables.remove_step(id);
            tables.check_owner(user_id, step.routine_id);
        };
        self.data.write(change).await
    }

    async fn schedules(&mut self, routine_ids: Vec<i32>) -> Result<Vec<Schedule>, Fault> {
        let query = |tables: &RoutinesTables| {
            let schedules = tables.schedules.values();
            schedules
                .filter(|item| routine_ids.contains(&item.routine_id))
                .copied()
                .collect()
        };
        self.data.read(query).await
    }

    async fn delete_schedules(&mut self, routine_id: i32) -> Result<(), Fault> {
        let user_id = self.user_id;
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, routine_id);
            tables
                .schedules
                .retain(|_, schedule| schedule.routine_id != routine_id);
        };
        self.data.write(change).await
    }

    async fn insert_schedules(&mut self, schedules: Vec<Schedule>) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let ids = self.data.next_ids(schedules.len());
        let rows = ids.iter().zip(schedules);
        let rows: Vec<(i32, Schedule)> = rows
            .map(|(id, item)| {
                (
                    *id,
                    Schedule {
                        id: Some(*id),
                        ..item
                    },
                )
            })
            .collect();
        let change = move |tables: &mut RoutinesTables| {
            rows.iter()
                .for_each(|(_, item)| tables.check_owner(user_id, item.routine_id));
            tables.schedules.extend(rows.iter().copied());
        };
        self.data.write(change).await?;
        Ok(ids)
    }

    async fn dismissed(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let query = |tables: &RoutinesTables| {
            let on_date = tables.dismissals.iter().filter(|(_, day)| *day == date);
            let owned = on_date.filter(|(id, _)| tables.routines[id].user_id == user_id);
            owned.map(|(id, _)| *id).collect()
        };
        self.data.read(query).await
    }

    async fn dismiss(&mut self, routine_id: i32, date: NaiveDate) -> Result<(), Fault> {
        let user_id = self.user_id;
        let oldest = date - Days::new(2);
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, routine_id);
            tables
                .dismissals
                .retain(|(id, day)| *id != routine_id || *day >= oldest);
            tables.dismissals.insert((routine_id, date));
        };
        self.data.write(change).await
    }

    async fn completed_on(&mut self, date: NaiveDate) -> Result<Vec<i32>, Fault> {
        let user_id = self.user_id;
        let is_completed = |item: &Execution| {
            item.user_id == user_id
                && item.date == date
                && item.status == ExecutionStatus::Completed
        };
        let executions = self.executions_where(is_completed).await?;
        let ids: BTreeSet<i32> = executions.iter().map(|item| item.routine_id).collect();
        Ok(ids.into_iter().collect())
    }

    async fn completed_dates(&mut self, routine_id: i32) -> Result<Vec<NaiveDate>, Fault> {
        let is_completed = |item: &Execution| {
            item.routine_id == routine_id && item.status == ExecutionStatus::Completed
        };
        let executions = self.executions_where(is_completed).await?;
        let dates: BTreeSet<NaiveDate> = executions.iter().map(|item| item.date).collect();
        Ok(dates.into_iter().collect())
    }

    async fn execution(&mut self, id: i32) -> Result<Option<Execution>, Fault> {
        self.data
            .read(|tables| tables.executions.get(&id).copied())
            .await
    }

    async fn active_execution(&mut self, routine_id: i32) -> Result<Option<Execution>, Fault> {
        let is_active = |item: &Execution| {
            item.routine_id == routine_id && item.status == ExecutionStatus::InProgress
        };
        Ok(self.executions_where(is_active).await?.pop())
    }

    async fn executions(&mut self, routine_id: i32, range: Range) -> Result<Vec<Execution>, Fault> {
        let in_range = |item: &Execution| {
            item.routine_id == routine_id && (range.start..=range.end).contains(&item.date)
        };
        self.executions_where(in_range).await
    }

    async fn insert_execution(&mut self, execution: Execution) -> Result<i32, Fault> {
        let user_id = self.user_id;
        let id = self.data.next_ids(1)[0];
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, execution.routine_id);
            tables.executions.insert(
                id,
                Execution {
                    id: Some(id),
                    ..execution
                },
            );
        };
        self.data.write(change).await?;
        Ok(id)
    }

    async fn finish_execution(&mut self, execution: Execution) -> Result<(), Fault> {
        let user_id = self.user_id;
        let id = execution.id.expect("stored executions have ids");
        let change = move |tables: &mut RoutinesTables| {
            tables.check_owner(user_id, execution.routine_id);
            let stored = tables.executions.insert(id, execution).expect("it exists");
            assert!(stored.status == ExecutionStatus::InProgress);
        };
        self.data.write(change).await
    }

    async fn step_completions(
        &mut self,
        execution_ids: Vec<i32>,
    ) -> Result<Vec<StepCompletion>, Fault> {
        let query = |tables: &RoutinesTables| {
            let completions = tables.completions.values();
            completions
                .filter(|item| execution_ids.contains(&item.execution_id))
                .copied()
                .collect()
        };
        self.data.read(query).await
    }

    async fn insert_step_completions(
        &mut self,
        completions: Vec<StepCompletion>,
    ) -> Result<(), Fault> {
        let ids = self.data.next_ids(completions.len());
        let rows = ids.into_iter().zip(completions);
        let rows: Vec<(i32, StepCompletion)> = rows
            .map(|(id, item)| {
                (
                    id,
                    StepCompletion {
                        id: Some(id),
                        ..item
                    },
                )
            })
            .collect();
        let change = move |tables: &mut RoutinesTables| {
            tables.completions.extend(rows.iter().copied());
        };
        self.data.write(change).await
    }

    async fn update_step_completion(&mut self, completion: StepCompletion) -> Result<(), Fault> {
        let id = completion.id.expect("stored completions have ids");
        let change = move |tables: &mut RoutinesTables| {
            let execution = &tables.executions[&completion.execution_id];
            assert!(execution.status == ExecutionStatus::InProgress);
            tables
                .completions
                .insert(id, completion)
                .expect("it exists");
        };
        self.data.write(change).await
    }

    async fn emit(&mut self, event: RoutineEvent) -> Result<(), Fault> {
        let payload = serde_json::to_string(&event).expect("events serialize");
        self.data.append(event.user_id, payload).await
    }

    async fn commit(self: Box<Self>) -> Result<(), Fault> {
        self.data.commit().await
    }
}
