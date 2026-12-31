use chrono::{NaiveTime, Timelike};
use contracts::remote::{Transfer, status_pure};
use contracts::wire::routines_transfer_server::RoutinesTransfer;
use contracts::wire::{
    ImportReply, RoutineRecord, RoutinesData, ScheduleRecord, StepRecord, UserRequest,
};
use foundation::fault::Fault;
use foundation::graphql::parse_time_pure;
use foundation::text::unique_names_pure;
use foundation::version::{Edit, raise_version};
use std::collections::BTreeMap;
use std::sync::Arc;
use tonic::{Request, Response, Status};

use crate::messages::ROUTINE_NAME;
use crate::model::{Routine, RoutineAction, Schedule, Step};
use crate::service::RoutinesService;
use crate::steps::{numbered_pure, ordered_pure, routines_ordered_pure, schedules_ordered_pure};

fn format_time_pure(time: NaiveTime) -> String {
    let format = if time.second() == 0 {
        "%H:%M"
    } else {
        "%H:%M:%S"
    };
    time.format(format).to_string()
}

fn time_pure(text: &str) -> Result<NaiveTime, Fault> {
    parse_time_pure(text).ok_or_else(|| Fault::internal_pure("an imported time is invalid"))
}

fn steps_pure(routine_id: i32, records: Vec<StepRecord>) -> Vec<Step> {
    let step = |record: StepRecord| Step {
        id: None,
        routine_id,
        text: record.text,
        notes: record.notes,
        position: record.position,
    };
    numbered_pure(ordered_pure(records.into_iter().map(step).collect()))
}

fn schedules_pure(routine_id: i32, records: Vec<ScheduleRecord>) -> Result<Vec<Schedule>, Fault> {
    let schedule = |record: ScheduleRecord| {
        Ok(Schedule {
            id: None,
            routine_id,
            day_of_week: record.day_of_week,
            prompt_time: record.prompt_time.as_deref().map(time_pure).transpose()?,
        })
    };
    records.into_iter().map(schedule).collect()
}

fn records_pure(
    routines: Vec<Routine>,
    steps: Vec<Step>,
    schedules: Vec<Schedule>,
) -> Vec<RoutineRecord> {
    let mut step_groups = BTreeMap::<i32, Vec<StepRecord>>::new();
    for step in ordered_pure(steps) {
        step_groups
            .entry(step.routine_id)
            .or_default()
            .push(StepRecord {
                id: step.id.expect("stored steps have ids"),
                text: step.text,
                notes: step.notes,
                position: step.position,
            });
    }
    let mut schedule_groups = BTreeMap::<i32, Vec<ScheduleRecord>>::new();
    for schedule in schedules_ordered_pure(schedules) {
        schedule_groups
            .entry(schedule.routine_id)
            .or_default()
            .push(ScheduleRecord {
                day_of_week: schedule.day_of_week,
                prompt_time: schedule.prompt_time.map(format_time_pure),
            });
    }
    let record = |routine: Routine| RoutineRecord {
        id: routine.id,
        name: routine.name,
        steps: step_groups.remove(&routine.id).unwrap_or_default(),
        schedules: schedule_groups.remove(&routine.id).unwrap_or_default(),
    };
    routines_ordered_pure(routines)
        .into_iter()
        .map(record)
        .collect()
}

#[async_trait::async_trait]
impl Transfer<RoutinesData> for RoutinesService {
    async fn export(&self, user_id: i32) -> Result<RoutinesData, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let routines = transaction.routines().await?;
        let ids: Vec<i32> = routines.iter().map(|routine| routine.id).collect();
        let steps = transaction.steps(ids.clone()).await?;
        let schedules = transaction.schedules(ids).await?;
        Ok(RoutinesData {
            user_id,
            routines: records_pure(routines, steps, schedules),
        })
    }

    async fn import(&self, records: RoutinesData) -> Result<(), Fault> {
        if records.routines.is_empty() {
            return Ok(());
        }
        let mut transaction = self.store.write(records.user_id).await?;
        let taken = transaction
            .routines()
            .await?
            .into_iter()
            .map(|item| item.name)
            .collect();
        let names: Vec<&str> = records
            .routines
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        let names = unique_names_pure(&names, taken, ROUTINE_NAME.characters_max);
        let ids = transaction.insert_routines(names).await?;
        assert!(ids.len() == records.routines.len());
        let mut steps = Vec::new();
        let mut schedules = Vec::new();
        for (id, routine) in ids.into_iter().zip(records.routines) {
            steps.extend(steps_pure(id, routine.steps));
            schedules.extend(schedules_pure(id, routine.schedules)?);
        }
        if !steps.is_empty() {
            transaction.insert_steps(steps).await?;
        }
        if !schedules.is_empty() {
            transaction.insert_schedules(schedules).await?;
        }
        let version = raise_version(transaction.as_mut()).await?;
        let edit = Edit {
            user_id: records.user_id,
            version,
        };
        let action = RoutineAction::RoutineCreated;
        self.finish(transaction, edit, None, action).await
    }
}

pub struct TransferServer {
    pub service: Arc<RoutinesService>,
}

#[tonic::async_trait]
impl RoutinesTransfer for TransferServer {
    async fn export(
        &self,
        request: Request<UserRequest>,
    ) -> Result<Response<RoutinesData>, Status> {
        let records = self.service.export(request.into_inner().user_id).await;
        records.map(Response::new).map_err(status_pure)
    }

    async fn import(
        &self,
        request: Request<RoutinesData>,
    ) -> Result<Response<ImportReply>, Status> {
        let result = self.service.import(request.into_inner()).await;
        result
            .map(|()| Response::new(ImportReply {}))
            .map_err(status_pure)
    }
}
