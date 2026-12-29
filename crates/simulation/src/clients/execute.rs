use foundation::fault::Fault;
use identity::model::User;
use routines::analytics::{Analytics, Range};
use routines::model::{Execution, ExecutionDetail, HistoryEntry, StepCounts};
use std::sync::Arc;
use todos::model::{Instance, Todo};
use todos::service::Dates;

use crate::cluster::Cluster;
use crate::cluster::adapters::signed_pure;
use crate::models::account::{AccountOperation, AccountReply, account_pure};
use crate::models::kit::Id;
use crate::models::lists::{ListsOperation, ListsReply, line_pure};
use crate::models::routines::{
    Plan, Report, RoutinesOperation, RoutinesReply, mark_pure, run_pure, stage_pure,
};
use crate::models::todos::{Occurrence, Shown, TodosOperation, entry_pure};
use crate::models::user::{Operation, Reply, Upload};

fn shown_pure(todo: &Todo) -> Shown {
    let entry = entry_pure(todo, |id| usize::try_from(id).expect("ids are positive"));
    Shown {
        date: todo.assigned_date,
        position: todo.position,
        is_virtual: todo.id.is_none(),
        entry,
    }
}

const fn instance_pure(occurrence: Occurrence) -> Instance {
    Instance {
        recurring_todo_id: occurrence.series.id,
        date: occurrence.date,
    }
}

async fn change_todos(
    service: &todos::service::TodosService,
    user_id: i32,
    operation: TodosOperation,
) -> Result<Option<Todo>, Fault> {
    let todo = match operation {
        TodosOperation::Create(text, date, position) => {
            service.create(user_id, text, date, position).await
        }
        TodosOperation::EditText(target, text) => {
            service.update_text(user_id, target.id, text).await
        }
        TodosOperation::Move(target, position) => {
            service.update_position(user_id, target.id, position).await
        }
        TodosOperation::Reschedule(target, date) => {
            service.update_date(user_id, target.id, date).await
        }
        TodosOperation::Complete(target) => service.set_completed(user_id, target.id, true).await,
        TodosOperation::Uncomplete(target) => {
            service.set_completed(user_id, target.id, false).await
        }
        TodosOperation::Delete(target, all_future) => {
            service.delete(user_id, target.id, all_future).await?;
            return Ok(None);
        }
        TodosOperation::CompleteInstance(occurrence) => {
            service
                .complete_instance(user_id, instance_pure(occurrence))
                .await
        }
        TodosOperation::EditInstance(occurrence, text) => {
            service
                .update_instance_text(user_id, instance_pure(occurrence), text)
                .await
        }
        TodosOperation::MoveInstance(occurrence, position) => {
            let instance = instance_pure(occurrence);
            service
                .update_instance_position(user_id, instance, position)
                .await
        }
        TodosOperation::RescheduleInstance(occurrence, date) => {
            service
                .update_instance_date(user_id, instance_pure(occurrence), date)
                .await
        }
        TodosOperation::DeleteInstance(occurrence, all_future) => {
            service
                .delete_instance(user_id, instance_pure(occurrence), all_future)
                .await?;
            return Ok(None);
        }
    };
    todo.map(Some)
}

async fn change_lists(
    service: &lists::service::ListsService,
    user_id: i32,
    operation: ListsOperation,
) -> Result<ListsReply, Fault> {
    let list = |list: lists::model::List| ListsReply::List(Id::Known(list.id), list.name);
    let item = |item: lists::model::Item| ListsReply::Item(line_pure(&item), item.position);
    Ok(match operation {
        ListsOperation::ReadLists => {
            let lists = service.lists(user_id).await?.into_iter();
            ListsReply::Lists(lists.map(|list| (Id::Known(list.id), list.name)).collect())
        }
        ListsOperation::ReadItems(target) => {
            let items = service.items(user_id, target.id).await?;
            assert!(
                items
                    .iter()
                    .map(|item| item.position)
                    .eq((1..).take(items.len()))
            );
            ListsReply::Items(items.iter().map(line_pure).collect())
        }
        ListsOperation::CreateList(name) => list(service.create_list(user_id, name).await?),
        ListsOperation::RenameList(target, name) => {
            list(service.rename_list(user_id, target.id, name).await?)
        }
        ListsOperation::DeleteList(target) => {
            service.delete_list(user_id, target.id).await?;
            ListsReply::Deleted
        }
        ListsOperation::CreateItem(target, text, position) => item(
            service
                .create_item(user_id, target.id, text, position)
                .await?,
        ),
        ListsOperation::EditItem(target, id, text) => item(
            service
                .update_item_text(user_id, target.id, id, text)
                .await?,
        ),
        ListsOperation::MoveItem(target, id, position) => item(
            service
                .update_item_position(user_id, target.id, id, position)
                .await?,
        ),
        ListsOperation::CompleteItem(target, id, is_done) => item(
            service
                .set_item_completed(user_id, target.id, id, is_done)
                .await?,
        ),
        ListsOperation::DeleteItem(target, id) => {
            service.delete_item(user_id, target.id, id).await?;
            ListsReply::Deleted
        }
    })
}

const fn counts_pure(counts: StepCounts) -> [i32; 3] {
    [counts.total, counts.completed, counts.skipped]
}

fn detail_pure(detail: &ExecutionDetail) -> RoutinesReply {
    let marks = detail
        .steps
        .iter()
        .map(|result| Some(mark_pure(&result.completion)));
    let marks: Vec<_> = marks.collect();
    assert!(usize::try_from(detail.counts.total) == Ok(marks.len()));
    RoutinesReply::Run(Some(run_pure(&detail.execution, marks)))
}

fn report_pure(analytics: Analytics) -> RoutinesReply {
    RoutinesReply::Report(Report {
        calendar: analytics.calendar,
        current_streak: analytics.current_streak,
        longest_streak: analytics.longest_streak,
        rate: analytics.completion_rate,
        completions: analytics.total_completions,
        abandoned: analytics.total_abandoned,
        steps: analytics
            .steps
            .into_iter()
            .map(|step| {
                (
                    step.completed_count,
                    step.skipped_count,
                    step.completion_rate,
                )
            })
            .collect(),
    })
}

async fn read_routines(
    service: &routines::service::RoutinesService,
    user_id: i32,
    operation: &RoutinesOperation,
) -> Result<RoutinesReply, Fault> {
    Ok(match operation {
        RoutinesOperation::ReadAll => {
            let summaries = service.routines(user_id).await?.into_iter();
            let row = |row: routines::model::RoutineSummary| {
                (Id::Known(row.routine.id), row.routine.name, row.step_count)
            };
            RoutinesReply::Summaries(summaries.map(row).collect())
        }
        RoutinesOperation::Read(target) => {
            let detail = service.routine(user_id, target.id).await?;
            let schedule = detail.schedules.iter();
            RoutinesReply::Detail(Plan {
                id: Id::Known(detail.routine.id),
                name: detail.routine.name,
                stages: detail.steps.iter().map(stage_pure).collect(),
                schedule: schedule
                    .map(|item| (item.day_of_week, item.prompt_time))
                    .collect(),
                runs: Vec::new(),
                dismissed: Default::default(),
            })
        }
        RoutinesOperation::Prompts => {
            let prompts = service.prompts(user_id).await?.into_iter();
            let row = |row: routines::model::Prompt| {
                (
                    Id::Known(row.routine.id),
                    row.step_count,
                    row.scheduled_time,
                )
            };
            RoutinesReply::Prompts(prompts.map(row).collect())
        }
        RoutinesOperation::Active(target) => {
            let detail = service.active(user_id, target.id).await?;
            detail
                .as_ref()
                .map_or(RoutinesReply::Run(None), detail_pure)
        }
        RoutinesOperation::Analytics(target, start, end) => {
            let range = routines::analytics::range_pure(*start, *end)?;
            report_pure(service.analytics(user_id, target.id, range).await?)
        }
        RoutinesOperation::History(target, start, end) => {
            let range: Range = routines::analytics::range_pure(*start, *end)?;
            let history = service.history(user_id, target.id, range).await?;
            let run = |execution: &Execution| run_pure(execution, Vec::new());
            let row = |row: &HistoryEntry| (run(&row.execution), counts_pure(row.counts));
            RoutinesReply::History(history.iter().map(row).collect())
        }
        _ => unreachable!("changes are handled elsewhere"),
    })
}

async fn change_steps(
    service: &routines::service::RoutinesService,
    user_id: i32,
    operation: RoutinesOperation,
) -> Result<RoutinesReply, Fault> {
    let step = match operation {
        RoutinesOperation::AddStep(target, text, notes, position) => {
            service
                .create_step(user_id, target.id, text, notes, position)
                .await?
        }
        RoutinesOperation::EditStep(target, id, text) => {
            service
                .update_step_text(user_id, target.id, id, text)
                .await?
        }
        RoutinesOperation::NoteStep(target, id, notes) => {
            service
                .update_step_notes(user_id, target.id, id, notes)
                .await?
        }
        RoutinesOperation::MoveStep(target, id, position) => {
            service
                .update_step_position(user_id, target.id, id, position)
                .await?
        }
        RoutinesOperation::DeleteStep(target, id) => {
            service.delete_step(user_id, target.id, id).await?;
            return Ok(RoutinesReply::Nothing);
        }
        _ => unreachable!("only steps are changed here"),
    };
    Ok(RoutinesReply::Step(stage_pure(&step), step.position))
}

async fn change_routines(
    service: &routines::service::RoutinesService,
    user_id: i32,
    operation: RoutinesOperation,
) -> Result<RoutinesReply, Fault> {
    let summary = |row: routines::model::RoutineSummary| {
        RoutinesReply::Summary(Id::Known(row.routine.id), row.routine.name, row.step_count)
    };
    Ok(match operation {
        RoutinesOperation::ReadAll
        | RoutinesOperation::Read(_)
        | RoutinesOperation::Prompts
        | RoutinesOperation::Active(_)
        | RoutinesOperation::Analytics(..)
        | RoutinesOperation::History(..) => read_routines(service, user_id, &operation).await?,
        RoutinesOperation::Create(name) => summary(service.create_routine(user_id, name).await?),
        RoutinesOperation::Rename(target, name) => {
            summary(service.rename_routine(user_id, target.id, name).await?)
        }
        RoutinesOperation::Delete(target) => {
            service.delete_routine(user_id, target.id).await?;
            RoutinesReply::Nothing
        }
        RoutinesOperation::Schedule(target, entries) => {
            let schedules = service.set_schedules(user_id, target.id, entries).await?;
            let row = |item: &routines::model::Schedule| (item.day_of_week, item.prompt_time);
            RoutinesReply::Schedule(schedules.iter().map(row).collect())
        }
        RoutinesOperation::Dismiss(target) => {
            service.dismiss(user_id, target.id).await?;
            RoutinesReply::Nothing
        }
        RoutinesOperation::Start(target) => detail_pure(&service.start(user_id, target.id).await?),
        RoutinesOperation::QuickComplete(target, chosen) => {
            detail_pure(&service.quick_complete(user_id, target.id, chosen).await?)
        }
        RoutinesOperation::Mark(target, step_id, action) => {
            let result = service
                .complete_step(user_id, target.id, step_id, &action)
                .await?;
            RoutinesReply::Mark(mark_pure(&result.completion))
        }
        RoutinesOperation::End(target, status) => {
            detail_pure(&service.end_execution(user_id, target.id, status).await?)
        }
        _ => change_steps(service, user_id, operation).await?,
    })
}

fn account_reply_pure(user: &User) -> AccountReply {
    AccountReply::Account(Box::new(account_pure(user)))
}

async fn change_account(
    service: &identity::service::IdentityService,
    user_id: i32,
    operation: AccountOperation,
) -> Result<AccountReply, Fault> {
    Ok(match operation {
        AccountOperation::Register(email, password, timezone) => {
            AccountReply::Registered(service.register(email, password, timezone).await?)
        }
        AccountOperation::Login(email, password) => {
            let login = service.login(email, password).await?;
            let id = login.user.id.expect("stored users have ids");
            assert!(login.token == signed_pure(id));
            account_reply_pure(&login.user)
        }
        AccountOperation::Verify(token) => {
            service.verify_email(&token).await?;
            AccountReply::Nothing
        }
        AccountOperation::ResetPassword(token, password) => {
            service.reset_password(&token, password).await?;
            AccountReply::Nothing
        }
        AccountOperation::Me => account_reply_pure(&service.user(user_id).await?),
        AccountOperation::SetTimezone(timezone) => {
            account_reply_pure(&service.update_timezone(user_id, timezone).await?)
        }
        AccountOperation::SetColor(color) => {
            account_reply_pure(&service.update_accent_color(user_id, color).await?)
        }
    })
}

async fn import(
    service: &identity::service::IdentityService,
    user_id: i32,
    upload: Upload,
) -> Result<Reply, Fault> {
    let outcome = service.import(user_id, upload.format, upload.data).await?;
    match outcome.stats {
        None => Ok(Reply::Imported(false, 0)),
        Some(_) if !outcome.is_success => {
            assert!(outcome.message.contains("may or may not have been saved"));
            Err(Fault::internal_pure(outcome.message))
        }
        Some(stats) => Ok(Reply::Imported(true, stats.warnings.len())),
    }
}

pub async fn execute(
    cluster: &Arc<Cluster>,
    user_id: i32,
    operation: Operation,
) -> Result<Reply, Fault> {
    let world = &cluster.world;
    let instances = &cluster.instances;
    match operation {
        Operation::Account(operation) => {
            let work = |service: Arc<identity::service::IdentityService>| async move {
                change_account(&service, user_id, operation).await
            };
            instances
                .identity
                .call(world, work)
                .await
                .map(Reply::Account)
        }
        Operation::Import(upload) => {
            let work = |service: Arc<identity::service::IdentityService>| async move {
                import(&service, user_id, *upload).await
            };
            instances.identity.call(world, work).await
        }
        Operation::ReadTodos(start, end) => {
            let work = |running: Arc<crate::cluster::todos::Running>| async move {
                running
                    .service
                    .todos(user_id, Dates::Range(start, end))
                    .await
            };
            let todos = instances.todos.call(world, work).await?;
            Ok(Reply::Todos(todos.iter().map(shown_pure).collect()))
        }
        Operation::Todos(operation) => {
            let work = |running: Arc<crate::cluster::todos::Running>| async move {
                change_todos(&running.service, user_id, operation).await
            };
            let todo = instances.todos.call(world, work).await?;
            Ok(Reply::Todo(todo.as_ref().map(shown_pure)))
        }
        Operation::Lists(operation) => {
            let work = |running: Arc<crate::cluster::lists::Running>| async move {
                change_lists(&running.service, user_id, operation).await
            };
            instances.lists.call(world, work).await.map(Reply::Lists)
        }
        Operation::Routines(operation) => {
            let work = |running: Arc<crate::cluster::routines::Running>| async move {
                change_routines(&running.service, user_id, operation).await
            };
            instances
                .routines
                .call(world, work)
                .await
                .map(Reply::Routines)
        }
    }
}
