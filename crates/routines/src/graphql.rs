use async_graphql::{Context, Enum, InputObject, Json, Object, Result, SimpleObject, Subscription};
use foundation::graphql::{
    DateScalar, DateTimeScalar, TimeScalar, context_caller_pure, context_edit_pure,
};
use foundation::hub::Hub;
use futures::{Stream, StreamExt};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::analytics::{Analytics, range_pure};
use crate::messages;
use crate::model::{
    self, ExecutionDetail, ExecutionStatus, HistoryEntry, Prompt, RoutineSummary, Schedule, Step,
    StepResult, StepStatus,
};
use crate::service::RoutinesService;

pub struct Query;
pub struct Mutation;
pub struct Subscription;

#[derive(SimpleObject)]
pub struct Routine {
    id: i32,
    name: String,
    step_count: i32,
}

#[derive(SimpleObject)]
pub struct RoutineStep {
    id: i32,
    text: String,
    notes: Option<String>,
    position: i32,
}

#[derive(SimpleObject)]
pub struct RoutineSchedule {
    id: i32,
    day_of_week: i32,
    prompt_time: Option<TimeScalar>,
}

#[derive(InputObject)]
pub struct RoutineScheduleInput {
    day_of_week: i32,
    prompt_time: Option<TimeScalar>,
}

#[derive(SimpleObject)]
pub struct RoutineDetail {
    id: i32,
    name: String,
    steps: Vec<RoutineStep>,
    schedules: Vec<RoutineSchedule>,
}

#[derive(SimpleObject)]
pub struct PendingRoutinePrompt {
    routine_id: i32,
    routine_name: String,
    step_count: i32,
    scheduled_time: Option<TimeScalar>,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(remote = "ExecutionStatus")]
pub enum RoutineCompletionStatus {
    InProgress,
    Completed,
    Abandoned,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(remote = "StepStatus")]
pub enum RoutineStepStatus {
    Pending,
    Completed,
    Skipped,
}

#[derive(SimpleObject)]
pub struct RoutineStepCompletion {
    id: i32,
    step_id: i32,
    step_text: String,
    step_notes: Option<String>,
    step_position: i32,
    status: RoutineStepStatus,
    completed_at: Option<DateTimeScalar>,
}

#[derive(SimpleObject)]
pub struct RoutineCompletion {
    id: i32,
    routine_id: i32,
    routine_name: String,
    date: DateScalar,
    started_at: DateTimeScalar,
    completed_at: Option<DateTimeScalar>,
    status: RoutineCompletionStatus,
    step_completions: Vec<RoutineStepCompletion>,
    total_steps: i32,
    completed_steps: i32,
    skipped_steps: i32,
}

#[derive(SimpleObject)]
pub struct RoutineHistory {
    id: i32,
    date: DateScalar,
    started_at: DateTimeScalar,
    completed_at: Option<DateTimeScalar>,
    status: RoutineCompletionStatus,
    total_steps: i32,
    completed_steps: i32,
    skipped_steps: i32,
}

#[derive(SimpleObject)]
pub struct RoutineStepAnalytics {
    step_id: i32,
    step_text: String,
    completed_count: i32,
    skipped_count: i32,
    completion_rate: f64,
}

#[derive(SimpleObject)]
pub struct RoutineAnalytics {
    routine_id: i32,
    routine_name: String,
    calendar_data: Json<BTreeMap<String, String>>,
    current_streak: i32,
    longest_streak: i32,
    completion_rate: f64,
    total_completions: i32,
    total_abandoned: i32,
    step_analytics: Vec<RoutineStepAnalytics>,
}

#[derive(SimpleObject)]
pub struct VersionedRoutines {
    version: i32,
    data: Vec<Routine>,
}

#[derive(SimpleObject)]
pub struct VersionedRoutineDetail {
    version: i32,
    data: RoutineDetail,
}

#[derive(SimpleObject)]
pub struct VersionedRoutinePrompts {
    version: i32,
    data: Vec<PendingRoutinePrompt>,
}

#[derive(SimpleObject)]
pub struct VersionedRoutineCompletion {
    version: i32,
    data: Option<RoutineCompletion>,
}

#[derive(SimpleObject)]
pub struct VersionedRoutineAnalytics {
    version: i32,
    data: RoutineAnalytics,
}

#[derive(SimpleObject)]
pub struct VersionedRoutineHistory {
    version: i32,
    data: Vec<RoutineHistory>,
}

#[derive(SimpleObject)]
#[graphql(shareable)]
pub struct MessageResult {
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
pub enum RoutineEventType {
    RoutineChanged,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(remote = "model::RoutineAction")]
pub enum RoutineAction {
    RoutineCreated,
    RoutineUpdated,
    RoutineDeleted,
    ExecutionStarted,
    ExecutionCompleted,
    ExecutionAbandoned,
    StepCompleted,
    PromptDismissed,
}

#[derive(SimpleObject)]
pub struct RoutineEventData {
    routine_id: Option<i32>,
    action: RoutineAction,
}

#[derive(SimpleObject)]
pub struct RoutineEvent {
    #[graphql(name = "type")]
    kind: RoutineEventType,
    version: i32,
    data: RoutineEventData,
    timestamp: DateTimeScalar,
}

const STORED: &str = "stored records have ids";

fn routine_pure(summary: RoutineSummary) -> Routine {
    Routine {
        id: summary.routine.id,
        name: summary.routine.name,
        step_count: summary.step_count,
    }
}

fn step_pure(step: Step) -> RoutineStep {
    RoutineStep {
        id: step.id.expect(STORED),
        text: step.text,
        notes: step.notes,
        position: step.position,
    }
}

fn schedule_pure(schedule: Schedule) -> RoutineSchedule {
    RoutineSchedule {
        id: schedule.id.expect(STORED),
        day_of_week: schedule.day_of_week,
        prompt_time: schedule.prompt_time.map(TimeScalar),
    }
}

fn detail_pure(detail: model::RoutineDetail) -> RoutineDetail {
    RoutineDetail {
        id: detail.routine.id,
        name: detail.routine.name,
        steps: detail.steps.into_iter().map(step_pure).collect(),
        schedules: detail.schedules.into_iter().map(schedule_pure).collect(),
    }
}

fn prompt_pure(prompt: Prompt) -> PendingRoutinePrompt {
    PendingRoutinePrompt {
        routine_id: prompt.routine.id,
        routine_name: prompt.routine.name,
        step_count: prompt.step_count,
        scheduled_time: prompt.scheduled_time.map(TimeScalar),
    }
}

fn step_result_pure(result: StepResult) -> RoutineStepCompletion {
    RoutineStepCompletion {
        id: result.completion.id.expect(STORED),
        step_id: result.completion.step_id,
        step_text: result.step.text,
        step_notes: result.step.notes,
        step_position: result.step.position,
        status: result.completion.status.into(),
        completed_at: result.completion.completed_at.map(DateTimeScalar),
    }
}

fn completion_pure(detail: ExecutionDetail) -> RoutineCompletion {
    RoutineCompletion {
        id: detail.execution.id.expect(STORED),
        routine_id: detail.execution.routine_id,
        routine_name: detail.routine_name,
        date: DateScalar(detail.execution.date),
        started_at: DateTimeScalar(detail.execution.started_at),
        completed_at: detail.execution.completed_at.map(DateTimeScalar),
        status: detail.execution.status.into(),
        step_completions: detail.steps.into_iter().map(step_result_pure).collect(),
        total_steps: detail.counts.total,
        completed_steps: detail.counts.completed,
        skipped_steps: detail.counts.skipped,
    }
}

fn history_pure(entry: HistoryEntry) -> RoutineHistory {
    RoutineHistory {
        id: entry.execution.id.expect(STORED),
        date: DateScalar(entry.execution.date),
        started_at: DateTimeScalar(entry.execution.started_at),
        completed_at: entry.execution.completed_at.map(DateTimeScalar),
        status: entry.execution.status.into(),
        total_steps: entry.counts.total,
        completed_steps: entry.counts.completed,
        skipped_steps: entry.counts.skipped,
    }
}

fn analytics_pure(analytics: Analytics) -> RoutineAnalytics {
    let step = |step: crate::analytics::StepAnalytics| RoutineStepAnalytics {
        step_id: step.step_id,
        step_text: step.text,
        completed_count: step.completed_count,
        skipped_count: step.skipped_count,
        completion_rate: step.completion_rate,
    };
    RoutineAnalytics {
        routine_id: analytics.routine.id,
        routine_name: analytics.routine.name,
        calendar_data: Json(analytics.calendar),
        current_streak: analytics.current_streak,
        longest_streak: analytics.longest_streak,
        completion_rate: analytics.completion_rate,
        total_completions: analytics.total_completions,
        total_abandoned: analytics.total_abandoned,
        step_analytics: analytics.steps.into_iter().map(step).collect(),
    }
}

fn event_pure(event: model::RoutineEvent) -> RoutineEvent {
    RoutineEvent {
        kind: RoutineEventType::RoutineChanged,
        version: event.version,
        data: RoutineEventData {
            routine_id: event.routine_id,
            action: event.action.into(),
        },
        timestamp: DateTimeScalar(event.at),
    }
}

fn message_pure(message: &str) -> MessageResult {
    MessageResult {
        message: message.to_owned(),
    }
}

fn service_pure<'context>(context: &Context<'context>) -> &'context RoutinesService {
    context.data_unchecked::<Arc<RoutinesService>>()
}

#[Object]
impl Query {
    async fn routines(&self, context: &Context<'_>) -> Result<VersionedRoutines> {
        let routines = service_pure(context)
            .routines(context_caller_pure(context)?)
            .await?;
        Ok(VersionedRoutines {
            version: routines.version,
            data: routines.data.into_iter().map(routine_pure).collect(),
        })
    }

    async fn routine(&self, context: &Context<'_>, id: i32) -> Result<VersionedRoutineDetail> {
        let detail = service_pure(context)
            .routine(context_caller_pure(context)?, id)
            .await?;
        Ok(VersionedRoutineDetail {
            version: detail.version,
            data: detail_pure(detail.data),
        })
    }

    async fn pending_routine_prompts(
        &self,
        context: &Context<'_>,
    ) -> Result<VersionedRoutinePrompts> {
        let prompts = service_pure(context)
            .prompts(context_caller_pure(context)?)
            .await?;
        Ok(VersionedRoutinePrompts {
            version: prompts.version,
            data: prompts.data.into_iter().map(prompt_pure).collect(),
        })
    }

    async fn active_routine_execution(
        &self,
        context: &Context<'_>,
        routine_id: i32,
    ) -> Result<VersionedRoutineCompletion> {
        let active = service_pure(context)
            .active(context_caller_pure(context)?, routine_id)
            .await?;
        Ok(VersionedRoutineCompletion {
            version: active.version,
            data: active.data.map(completion_pure),
        })
    }

    async fn routine_analytics(
        &self,
        context: &Context<'_>,
        routine_id: i32,
        start_date: DateScalar,
        end_date: DateScalar,
    ) -> Result<VersionedRoutineAnalytics> {
        let user_id = context_caller_pure(context)?;
        let range = range_pure(start_date.0, end_date.0)?;
        let analytics = service_pure(context)
            .analytics(user_id, routine_id, range)
            .await?;
        Ok(VersionedRoutineAnalytics {
            version: analytics.version,
            data: analytics_pure(analytics.data),
        })
    }

    async fn routine_history(
        &self,
        context: &Context<'_>,
        routine_id: i32,
        start_date: DateScalar,
        end_date: DateScalar,
    ) -> Result<VersionedRoutineHistory> {
        let user_id = context_caller_pure(context)?;
        let range = range_pure(start_date.0, end_date.0)?;
        let history = service_pure(context)
            .history(user_id, routine_id, range)
            .await?;
        Ok(VersionedRoutineHistory {
            version: history.version,
            data: history.data.into_iter().map(history_pure).collect(),
        })
    }
}

#[Object]
impl Mutation {
    async fn create_routine(
        &self,
        context: &Context<'_>,
        version: i32,
        name: String,
    ) -> Result<Routine> {
        Ok(routine_pure(
            service_pure(context)
                .create_routine(context_edit_pure(context, version)?, name)
                .await?,
        ))
    }

    async fn update_routine_name(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
        name: String,
    ) -> Result<Routine> {
        Ok(routine_pure(
            service_pure(context)
                .rename_routine(context_edit_pure(context, version)?, id, name)
                .await?,
        ))
    }

    async fn delete_routine(
        &self,
        context: &Context<'_>,
        version: i32,
        id: i32,
    ) -> Result<MessageResult> {
        service_pure(context)
            .delete_routine(context_edit_pure(context, version)?, id)
            .await?;
        Ok(message_pure(messages::ROUTINE_DELETED))
    }

    async fn create_routine_step(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        text: String,
        notes: Option<String>,
        position: Option<i32>,
    ) -> Result<RoutineStep> {
        let edit = context_edit_pure(context, version)?;
        let step = service_pure(context).create_step(edit, routine_id, text, notes, position);
        Ok(step_pure(step.await?))
    }

    async fn update_routine_step_text(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        step_id: i32,
        text: String,
    ) -> Result<RoutineStep> {
        let edit = context_edit_pure(context, version)?;
        let step = service_pure(context)
            .update_step_text(edit, routine_id, step_id, text)
            .await?;
        Ok(step_pure(step))
    }

    async fn update_routine_step_notes(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        step_id: i32,
        notes: Option<String>,
    ) -> Result<RoutineStep> {
        let edit = context_edit_pure(context, version)?;
        let step = service_pure(context)
            .update_step_notes(edit, routine_id, step_id, notes)
            .await?;
        Ok(step_pure(step))
    }

    async fn update_routine_step_position(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        step_id: i32,
        position: i32,
    ) -> Result<RoutineStep> {
        let edit = context_edit_pure(context, version)?;
        let step = service_pure(context).update_step_position(edit, routine_id, step_id, position);
        Ok(step_pure(step.await?))
    }

    async fn delete_routine_step(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        step_id: i32,
    ) -> Result<MessageResult> {
        service_pure(context)
            .delete_step(context_edit_pure(context, version)?, routine_id, step_id)
            .await?;
        Ok(message_pure(messages::STEP_DELETED))
    }

    async fn set_routine_schedules(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        schedules: Option<Vec<RoutineScheduleInput>>,
    ) -> Result<Vec<RoutineSchedule>> {
        let edit = context_edit_pure(context, version)?;
        let entries = schedules.unwrap_or_default().into_iter();
        let entries = entries
            .map(|entry| (entry.day_of_week, entry.prompt_time.map(|time| time.0)))
            .collect();
        let schedules = service_pure(context)
            .set_schedules(edit, routine_id, entries)
            .await?;
        Ok(schedules.into_iter().map(schedule_pure).collect())
    }

    async fn dismiss_routine_prompt(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
    ) -> Result<MessageResult> {
        service_pure(context)
            .dismiss(context_edit_pure(context, version)?, routine_id)
            .await?;
        Ok(message_pure(messages::PROMPT_DISMISSED))
    }

    async fn quick_complete_routine(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
        completed_step_ids: Option<Vec<i32>>,
    ) -> Result<RoutineCompletion> {
        let edit = context_edit_pure(context, version)?;
        let chosen = completed_step_ids.unwrap_or_default();
        Ok(completion_pure(
            service_pure(context)
                .quick_complete(edit, routine_id, chosen)
                .await?,
        ))
    }

    async fn start_routine(
        &self,
        context: &Context<'_>,
        version: i32,
        routine_id: i32,
    ) -> Result<RoutineCompletion> {
        Ok(completion_pure(
            service_pure(context)
                .start(context_edit_pure(context, version)?, routine_id)
                .await?,
        ))
    }

    async fn complete_routine_step(
        &self,
        context: &Context<'_>,
        version: i32,
        completion_id: i32,
        step_id: i32,
        action: String,
    ) -> Result<RoutineStepCompletion> {
        let edit = context_edit_pure(context, version)?;
        let result = service_pure(context).complete_step(edit, completion_id, step_id, &action);
        Ok(step_result_pure(result.await?))
    }

    async fn finish_routine_execution(
        &self,
        context: &Context<'_>,
        version: i32,
        completion_id: i32,
    ) -> Result<RoutineCompletion> {
        let edit = context_edit_pure(context, version)?;
        let status = ExecutionStatus::Completed;
        Ok(completion_pure(
            service_pure(context)
                .end_execution(edit, completion_id, status)
                .await?,
        ))
    }

    async fn abandon_routine_execution(
        &self,
        context: &Context<'_>,
        version: i32,
        completion_id: i32,
    ) -> Result<RoutineCompletion> {
        let edit = context_edit_pure(context, version)?;
        let status = ExecutionStatus::Abandoned;
        Ok(completion_pure(
            service_pure(context)
                .end_execution(edit, completion_id, status)
                .await?,
        ))
    }
}

#[Subscription]
impl Subscription {
    async fn routine_events(
        &self,
        context: &Context<'_>,
    ) -> Result<impl Stream<Item = RoutineEvent> + use<>> {
        let user_id = context_caller_pure(context)?;
        let hub = context.data_unchecked::<Arc<Hub<model::RoutineEvent>>>();
        Ok(hub.subscribe(user_id)?.map(event_pure))
    }
}
