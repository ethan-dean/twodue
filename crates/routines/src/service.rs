use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use foundation::fault::Fault;
use foundation::ports::Clock;
use foundation::text::{ITEM_TEXT, check_text_pure, is_blank_pure};
use foundation::timezones::Timezones;
use foundation::version::{Edit, Versioned, accept_edit};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::analytics::{
    Analytics, AnalyticsInput, Range, analytics_pure, detail_pure, history_pure,
};
use crate::messages;
use crate::model::{
    Execution, ExecutionDetail, ExecutionStatus, HistoryEntry, Prompt, Routine, RoutineAction,
    RoutineDetail, RoutineEvent, RoutineSummary, Schedule, Step, StepCompletion, StepResult,
    StepStatus, count_pure,
};
use crate::steps::{
    action_pure, changed_pure, check_notes_pure, clean_notes_pure, day_of_week_pure, insert_pure,
    numbered_pure, ordered_pure, reorder_pure, routines_ordered_pure, schedules_ordered_pure,
    schedules_pure, step_counts_pure,
};
use crate::store::{RoutinesStore, RoutinesTransaction};

type Transaction<'a> = &'a mut dyn RoutinesTransaction;

pub struct RoutinesService {
    pub store: Arc<dyn RoutinesStore>,
    pub clock: Arc<dyn Clock>,
    pub timezones: Arc<Timezones>,
}

async fn owned_routine(
    transaction: Transaction<'_>,
    user_id: i32,
    id: i32,
) -> Result<Routine, Fault> {
    match transaction.routine(id).await? {
        None => Err(Fault::rejected_pure(messages::ROUTINE_NOT_FOUND)),
        Some(routine) if routine.user_id != user_id => {
            Err(Fault::rejected_pure(messages::ROUTINE_NOT_OWNED))
        }
        Some(routine) => Ok(routine),
    }
}

async fn owned_execution(
    transaction: Transaction<'_>,
    user_id: i32,
    id: i32,
) -> Result<Execution, Fault> {
    match transaction.execution(id).await? {
        None => Err(Fault::rejected_pure(messages::EXECUTION_NOT_FOUND)),
        Some(execution) if execution.user_id != user_id => {
            Err(Fault::rejected_pure(messages::EXECUTION_NOT_OWNED))
        }
        Some(execution) => Ok(execution),
    }
}

async fn located_steps(
    transaction: Transaction<'_>,
    user_id: i32,
    routine_id: i32,
    step_id: i32,
) -> Result<(Vec<Step>, usize), Fault> {
    owned_routine(transaction, user_id, routine_id).await?;
    match transaction.step(step_id).await? {
        None => return Err(Fault::rejected_pure(messages::STEP_NOT_FOUND)),
        Some(step) if step.routine_id != routine_id => {
            return Err(Fault::rejected_pure(messages::STEP_NOT_IN_ROUTINE));
        }
        Some(_) => {}
    }
    let steps = ordered_pure(transaction.steps(vec![routine_id]).await?);
    let index = steps.iter().position(|step| step.id == Some(step_id));
    Ok((steps, index.expect("a stored step is in its routine")))
}

async fn save_changes(
    transaction: Transaction<'_>,
    before: &[Step],
    after: &[Step],
) -> Result<(), Fault> {
    let changed = changed_pure(before, after);
    if changed.is_empty() {
        return Ok(());
    }
    transaction.update_steps(changed).await
}

async fn check_name_free(transaction: Transaction<'_>, name: &str) -> Result<(), Fault> {
    if transaction
        .routines()
        .await?
        .iter()
        .any(|routine| routine.name == name)
    {
        return Err(Fault::rejected_pure(messages::ROUTINE_NAME_TAKEN));
    }
    Ok(())
}

async fn load_detail(
    transaction: Transaction<'_>,
    execution: Execution,
    routine_name: String,
) -> Result<ExecutionDetail, Fault> {
    let id = execution.id.expect("stored executions have ids");
    let steps = ordered_pure(transaction.steps(vec![execution.routine_id]).await?);
    let completions = transaction.step_completions(vec![id]).await?;
    Ok(detail_pure(execution, routine_name, &steps, &completions))
}

async fn insert_execution(
    transaction: Transaction<'_>,
    mut execution: Execution,
    status: impl Fn(i32) -> StepStatus + Send,
) -> Result<Execution, Fault> {
    assert!(execution.id.is_none());
    let execution_id = transaction.insert_execution(execution).await?;
    execution.id = Some(execution_id);
    let steps = transaction.steps(vec![execution.routine_id]).await?;
    let completion = |step_id: i32| StepCompletion {
        id: None,
        execution_id,
        step_id,
        status: status(step_id),
        completed_at: execution.completed_at,
    };
    let completions: Vec<StepCompletion> = steps
        .iter()
        .filter_map(|step| step.id)
        .map(completion)
        .collect();
    if !completions.is_empty() {
        transaction.insert_step_completions(completions).await?;
    }
    Ok(execution)
}

const fn finished_pure(
    execution: Execution,
    status: ExecutionStatus,
    at: DateTime<Utc>,
) -> Execution {
    assert!(matches!(execution.status, ExecutionStatus::InProgress));
    assert!(!matches!(status, ExecutionStatus::InProgress));
    Execution {
        status,
        completed_at: Some(at),
        ..execution
    }
}

impl RoutinesService {
    async fn today(&self, user_id: i32) -> Result<NaiveDate, Fault> {
        self.timezones.today(user_id, self.clock.now()).await
    }

    async fn begin(&self, edit: Edit) -> Result<Box<dyn RoutinesTransaction>, Fault> {
        let mut transaction = self.store.write(edit.user_id).await?;
        accept_edit(transaction.as_mut(), edit).await?;
        Ok(transaction)
    }

    pub(crate) async fn finish(
        &self,
        mut transaction: Box<dyn RoutinesTransaction>,
        edit: Edit,
        routine_id: Option<i32>,
        action: RoutineAction,
    ) -> Result<(), Fault> {
        assert!(edit.version > 0);
        assert!(routine_id.is_none_or(|id| id > 0));
        let event = RoutineEvent {
            user_id: edit.user_id,
            version: edit.version,
            routine_id,
            action,
            at: self.clock.now(),
        };
        transaction.emit(event).await?;
        transaction.commit().await
    }

    pub async fn routines(&self, user_id: i32) -> Result<Versioned<Vec<RoutineSummary>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let routines = routines_ordered_pure(transaction.routines().await?);
        let ids = routines.iter().map(|routine| routine.id).collect();
        let counts = step_counts_pure(&transaction.steps(ids).await?);
        let summary = |routine: Routine| RoutineSummary {
            step_count: counts.get(&routine.id).copied().unwrap_or(0),
            routine,
        };
        Ok(Versioned {
            version: transaction.version().await?,
            data: routines.into_iter().map(summary).collect(),
        })
    }

    pub async fn routine(&self, user_id: i32, id: i32) -> Result<Versioned<RoutineDetail>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let routine = owned_routine(transaction.as_mut(), user_id, id).await?;
        let steps = ordered_pure(transaction.steps(vec![id]).await?);
        let schedules = schedules_ordered_pure(transaction.schedules(vec![id]).await?);
        Ok(Versioned {
            version: transaction.version().await?,
            data: RoutineDetail {
                routine,
                steps,
                schedules,
            },
        })
    }

    pub async fn create_routine(&self, edit: Edit, name: String) -> Result<RoutineSummary, Fault> {
        check_text_pure(&name, messages::ROUTINE_NAME)?;
        let mut transaction = self.begin(edit).await?;
        check_name_free(transaction.as_mut(), &name).await?;
        let ids = transaction.insert_routines(vec![name.clone()]).await?;
        assert!(ids.len() == 1);
        self.finish(
            transaction,
            edit,
            Some(ids[0]),
            RoutineAction::RoutineCreated,
        )
        .await?;
        Ok(RoutineSummary {
            routine: Routine {
                id: ids[0],
                user_id: edit.user_id,
                name,
            },
            step_count: 0,
        })
    }

    pub async fn rename_routine(
        &self,
        edit: Edit,
        id: i32,
        name: String,
    ) -> Result<RoutineSummary, Fault> {
        check_text_pure(&name, messages::ROUTINE_NAME)?;
        let mut transaction = self.begin(edit).await?;
        let routine = owned_routine(transaction.as_mut(), edit.user_id, id).await?;
        if routine.name != name {
            check_name_free(transaction.as_mut(), &name).await?;
            transaction.rename_routine(id, name.clone()).await?;
        }
        let step_count = count_pure(&transaction.steps(vec![id]).await?);
        self.finish(transaction, edit, Some(id), RoutineAction::RoutineUpdated)
            .await?;
        Ok(RoutineSummary {
            routine: Routine { name, ..routine },
            step_count,
        })
    }

    pub async fn delete_routine(&self, edit: Edit, id: i32) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        owned_routine(transaction.as_mut(), edit.user_id, id).await?;
        transaction.delete_routine(id).await?;
        self.finish(transaction, edit, Some(id), RoutineAction::RoutineDeleted)
            .await
    }

    pub async fn create_step(
        &self,
        edit: Edit,
        routine_id: i32,
        text: String,
        notes: Option<String>,
        position: Option<i32>,
    ) -> Result<Step, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        check_notes_pure(notes.as_deref())?;
        let mut transaction = self.begin(edit).await?;
        owned_routine(transaction.as_mut(), edit.user_id, routine_id).await?;
        let before = ordered_pure(transaction.steps(vec![routine_id]).await?);
        let notes = clean_notes_pure(notes);
        let step = Step {
            id: None,
            routine_id,
            text,
            notes,
            position: 0,
        };
        let (after, index) = insert_pure(before.clone(), step, position)?;
        save_changes(transaction.as_mut(), &before, &after).await?;
        let mut step = after[index].clone();
        step.id = transaction
            .insert_steps(vec![step.clone()])
            .await?
            .first()
            .copied();
        assert!(step.id.is_some());
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await?;
        Ok(step)
    }

    pub async fn update_step_text(
        &self,
        edit: Edit,
        routine_id: i32,
        step_id: i32,
        text: String,
    ) -> Result<Step, Fault> {
        check_text_pure(&text, ITEM_TEXT)?;
        let mut transaction = self.begin(edit).await?;
        let (steps, index) =
            located_steps(transaction.as_mut(), edit.user_id, routine_id, step_id).await?;
        let step = Step {
            text,
            ..steps[index].clone()
        };
        transaction.update_steps(vec![step.clone()]).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await?;
        Ok(step)
    }

    pub async fn update_step_notes(
        &self,
        edit: Edit,
        routine_id: i32,
        step_id: i32,
        notes: Option<String>,
    ) -> Result<Step, Fault> {
        check_notes_pure(notes.as_deref())?;
        let mut transaction = self.begin(edit).await?;
        let (steps, index) =
            located_steps(transaction.as_mut(), edit.user_id, routine_id, step_id).await?;
        let step = Step {
            notes: clean_notes_pure(notes),
            ..steps[index].clone()
        };
        transaction.update_steps(vec![step.clone()]).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await?;
        Ok(step)
    }

    pub async fn update_step_position(
        &self,
        edit: Edit,
        routine_id: i32,
        step_id: i32,
        position: i32,
    ) -> Result<Step, Fault> {
        let mut transaction = self.begin(edit).await?;
        let (before, index) =
            located_steps(transaction.as_mut(), edit.user_id, routine_id, step_id).await?;
        let after = reorder_pure(before.clone(), index, position)?;
        save_changes(transaction.as_mut(), &before, &after).await?;
        let step = after.into_iter().find(|step| step.id == Some(step_id));
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await?;
        Ok(step.expect("reordering keeps every step"))
    }

    pub async fn delete_step(
        &self,
        edit: Edit,
        routine_id: i32,
        step_id: i32,
    ) -> Result<(), Fault> {
        let mut transaction = self.begin(edit).await?;
        let (before, index) =
            located_steps(transaction.as_mut(), edit.user_id, routine_id, step_id).await?;
        let mut remaining = before.clone();
        remaining.remove(index);
        transaction.delete_step(step_id).await?;
        save_changes(transaction.as_mut(), &before, &numbered_pure(remaining)).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await
    }

    pub async fn set_schedules(
        &self,
        edit: Edit,
        routine_id: i32,
        entries: Vec<(i32, Option<NaiveTime>)>,
    ) -> Result<Vec<Schedule>, Fault> {
        let mut schedules = schedules_pure(routine_id, &entries)?;
        let mut transaction = self.begin(edit).await?;
        owned_routine(transaction.as_mut(), edit.user_id, routine_id).await?;
        transaction.delete_schedules(routine_id).await?;
        if !schedules.is_empty() {
            let ids = transaction.insert_schedules(schedules.clone()).await?;
            assert!(ids.len() == schedules.len());
            for (schedule, id) in schedules.iter_mut().zip(ids) {
                schedule.id = Some(id);
            }
        }
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::RoutineUpdated,
        )
        .await?;
        Ok(schedules)
    }

    pub async fn prompts(&self, user_id: i32) -> Result<Versioned<Vec<Prompt>>, Fault> {
        let today = self.today(user_id).await?;
        let mut transaction = self.store.read(user_id).await?;
        let routines = routines_ordered_pure(transaction.routines().await?);
        let ids: Vec<i32> = routines.iter().map(|routine| routine.id).collect();
        let mut schedules = transaction.schedules(ids.clone()).await?;
        schedules.retain(|item| item.day_of_week == day_of_week_pure(today));
        let mut hidden: BTreeSet<i32> = transaction.dismissed(today).await?.into_iter().collect();
        hidden.extend(transaction.completed_on(today).await?);
        let counts = step_counts_pure(&transaction.steps(ids).await?);
        let schedules: BTreeMap<i32, Schedule> = schedules
            .into_iter()
            .map(|item| (item.routine_id, item))
            .collect();
        let prompt = |routine: Routine| {
            let schedule = schedules.get(&routine.id)?;
            let is_pending = schedule.prompt_time.is_some() && !hidden.contains(&routine.id);
            is_pending.then(|| Prompt {
                step_count: counts.get(&routine.id).copied().unwrap_or(0),
                scheduled_time: schedule.prompt_time,
                routine,
            })
        };
        Ok(Versioned {
            version: transaction.version().await?,
            data: routines.into_iter().filter_map(prompt).collect(),
        })
    }

    pub async fn dismiss(&self, edit: Edit, routine_id: i32) -> Result<(), Fault> {
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        owned_routine(transaction.as_mut(), edit.user_id, routine_id).await?;
        transaction.dismiss(routine_id, today).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::PromptDismissed,
        )
        .await
    }

    pub async fn active(
        &self,
        user_id: i32,
        routine_id: i32,
    ) -> Result<Versioned<Option<ExecutionDetail>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        let routine = owned_routine(transaction.as_mut(), user_id, routine_id).await?;
        let mut data = None;
        if let Some(execution) = transaction.active_execution(routine_id).await? {
            let detail = load_detail(transaction.as_mut(), execution, routine.name).await?;
            data = Some(detail);
        }
        Ok(Versioned {
            version: transaction.version().await?,
            data,
        })
    }

    pub async fn start(&self, edit: Edit, routine_id: i32) -> Result<ExecutionDetail, Fault> {
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let routine = owned_routine(transaction.as_mut(), edit.user_id, routine_id).await?;
        if let Some(execution) = transaction.active_execution(routine_id).await? {
            let detail = load_detail(transaction.as_mut(), execution, routine.name).await?;
            let action = RoutineAction::ExecutionStarted;
            self.finish(transaction, edit, Some(routine_id), action)
                .await?;
            return Ok(detail);
        }
        let execution = Execution {
            id: None,
            user_id: edit.user_id,
            routine_id,
            date: today,
            started_at: self.clock.now(),
            completed_at: None,
            status: ExecutionStatus::InProgress,
        };
        let execution =
            insert_execution(transaction.as_mut(), execution, |_| StepStatus::Pending).await?;
        let detail = load_detail(transaction.as_mut(), execution, routine.name).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::ExecutionStarted,
        )
        .await?;
        Ok(detail)
    }

    pub async fn quick_complete(
        &self,
        edit: Edit,
        routine_id: i32,
        completed_step_ids: Vec<i32>,
    ) -> Result<ExecutionDetail, Fault> {
        let today = self.today(edit.user_id).await?;
        let mut transaction = self.begin(edit).await?;
        let routine = owned_routine(transaction.as_mut(), edit.user_id, routine_id).await?;
        if transaction.completed_on(today).await?.contains(&routine_id) {
            return Err(Fault::rejected_pure(messages::COMPLETED_TODAY));
        }
        let now = self.clock.now();
        if let Some(active) = transaction.active_execution(routine_id).await? {
            let abandoned = finished_pure(active, ExecutionStatus::Abandoned, now);
            transaction.finish_execution(abandoned).await?;
        }
        let execution = Execution {
            id: None,
            user_id: edit.user_id,
            routine_id,
            date: today,
            started_at: now,
            completed_at: Some(now),
            status: ExecutionStatus::Completed,
        };
        let chosen: BTreeSet<i32> = completed_step_ids.into_iter().collect();
        let status = move |step_id: i32| {
            let is_completed = chosen.is_empty() || chosen.contains(&step_id);
            if is_completed {
                StepStatus::Completed
            } else {
                StepStatus::Skipped
            }
        };
        let execution = insert_execution(transaction.as_mut(), execution, status).await?;
        let detail = load_detail(transaction.as_mut(), execution, routine.name).await?;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::ExecutionCompleted,
        )
        .await?;
        Ok(detail)
    }

    pub async fn complete_step(
        &self,
        edit: Edit,
        execution_id: i32,
        step_id: i32,
        action: &str,
    ) -> Result<StepResult, Fault> {
        if is_blank_pure(action) {
            return Err(Fault::rejected_pure(messages::ACTION_REQUIRED));
        }
        let mut transaction = self.begin(edit).await?;
        let execution = owned_execution(transaction.as_mut(), edit.user_id, execution_id).await?;
        if execution.status != ExecutionStatus::InProgress {
            return Err(Fault::rejected_pure(messages::EXECUTION_LOCKED));
        }
        let completions = transaction.step_completions(vec![execution_id]).await?;
        let completion = completions.into_iter().find(|item| item.step_id == step_id);
        let Some(completion) = completion else {
            return Err(Fault::rejected_pure(messages::STEP_COMPLETION_NOT_FOUND));
        };
        let status = action_pure(action)?;
        let completed_at = Some(self.clock.now());
        let completion = StepCompletion {
            status,
            completed_at,
            ..completion
        };
        transaction.update_step_completion(completion).await?;
        let step = transaction.step(step_id).await?;
        let step = step.expect("a step completion belongs to a stored step");
        let routine_id = execution.routine_id;
        self.finish(
            transaction,
            edit,
            Some(routine_id),
            RoutineAction::StepCompleted,
        )
        .await?;
        Ok(StepResult { completion, step })
    }

    pub async fn end_execution(
        &self,
        edit: Edit,
        execution_id: i32,
        status: ExecutionStatus,
    ) -> Result<ExecutionDetail, Fault> {
        let mut transaction = self.begin(edit).await?;
        let execution = owned_execution(transaction.as_mut(), edit.user_id, execution_id).await?;
        if execution.status != ExecutionStatus::InProgress {
            return Err(Fault::rejected_pure(messages::EXECUTION_FINISHED));
        }
        let execution = finished_pure(execution, status, self.clock.now());
        transaction.finish_execution(execution).await?;
        let routine =
            owned_routine(transaction.as_mut(), edit.user_id, execution.routine_id).await?;
        let detail = load_detail(transaction.as_mut(), execution, routine.name).await?;
        let action = if status == ExecutionStatus::Completed {
            RoutineAction::ExecutionCompleted
        } else {
            RoutineAction::ExecutionAbandoned
        };
        self.finish(transaction, edit, Some(execution.routine_id), action)
            .await?;
        Ok(detail)
    }

    pub async fn analytics(
        &self,
        user_id: i32,
        routine_id: i32,
        range: Range,
    ) -> Result<Versioned<Analytics>, Fault> {
        let today = self.today(user_id).await?;
        let mut transaction = self.store.read(user_id).await?;
        let routine = owned_routine(transaction.as_mut(), user_id, routine_id).await?;
        let executions = transaction.executions(routine_id, range).await?;
        let ids = executions
            .iter()
            .filter_map(|execution| execution.id)
            .collect();
        let input = AnalyticsInput {
            routine,
            range,
            today,
            executions,
            schedules: transaction.schedules(vec![routine_id]).await?,
            completed_dates: transaction.completed_dates(routine_id).await?,
            steps: ordered_pure(transaction.steps(vec![routine_id]).await?),
            step_completions: transaction.step_completions(ids).await?,
        };
        Ok(Versioned {
            version: transaction.version().await?,
            data: analytics_pure(input),
        })
    }

    pub async fn history(
        &self,
        user_id: i32,
        routine_id: i32,
        range: Range,
    ) -> Result<Versioned<Vec<HistoryEntry>>, Fault> {
        let mut transaction = self.store.read(user_id).await?;
        owned_routine(transaction.as_mut(), user_id, routine_id).await?;
        let executions = transaction.executions(routine_id, range).await?;
        let ids = executions
            .iter()
            .filter_map(|execution| execution.id)
            .collect();
        let completions = transaction.step_completions(ids).await?;
        Ok(Versioned {
            version: transaction.version().await?,
            data: history_pure(executions, &completions),
        })
    }
}
