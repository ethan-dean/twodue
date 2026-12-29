use async_graphql::{Context, Enum, Json, Object, Result, SimpleObject};
use foundation::fault::Fault;
use foundation::graphql::{DateScalar, DateTimeScalar, context_caller_pure};
use std::sync::Arc;

use crate::export::ExportFile;
use crate::import::{Format, Outcome};
use crate::messages;
use crate::model;
use crate::records::Stats;
use crate::rules::timezone_names_pure;
use crate::service::IdentityService;

pub struct Query;
pub struct Mutation;

#[derive(SimpleObject)]
pub struct User {
    id: i32,
    email: String,
    timezone: String,
    accent_color: Option<String>,
    created_at: DateTimeScalar,
    updated_at: DateTimeScalar,
}

#[derive(SimpleObject)]
pub struct AuthPayload {
    token: String,
    user: User,
}

#[derive(SimpleObject)]
pub struct RegistrationPayload {
    message: String,
    email: String,
}

#[derive(SimpleObject)]
#[graphql(shareable)]
pub struct MessageResult {
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(remote = "Format")]
pub enum ImportFormat {
    Todue,
    Teuxdeux,
}

#[derive(SimpleObject)]
pub struct ImportStats {
    todos_imported: i32,
    recurring_todos_imported: i32,
    later_lists_imported: i32,
    later_list_todos_imported: i32,
    routines_imported: i32,
    routine_steps_imported: i32,
    skip_recurring_imported: i32,
    warnings: Vec<String>,
}

#[derive(SimpleObject)]
pub struct ImportResult {
    success: bool,
    message: String,
    stats: Option<ImportStats>,
}

fn user_pure(user: model::User) -> User {
    User {
        id: user.id.expect("stored users have ids"),
        email: user.email,
        timezone: user.timezone,
        accent_color: user.accent_color,
        created_at: DateTimeScalar(user.created_at),
        updated_at: DateTimeScalar(user.updated_at),
    }
}

fn stats_pure(stats: Stats) -> ImportStats {
    ImportStats {
        todos_imported: stats.todos,
        recurring_todos_imported: stats.recurring,
        later_lists_imported: stats.lists,
        later_list_todos_imported: stats.list_items,
        routines_imported: stats.routines,
        routine_steps_imported: stats.routine_steps,
        skip_recurring_imported: stats.skips,
        warnings: stats.warnings,
    }
}

fn outcome_pure(outcome: Outcome) -> ImportResult {
    ImportResult {
        success: outcome.is_success,
        message: outcome.message,
        stats: outcome.stats.map(stats_pure),
    }
}

fn message_pure(message: &str) -> MessageResult {
    MessageResult {
        message: message.to_owned(),
    }
}

fn service_pure<'context>(context: &Context<'context>) -> &'context IdentityService {
    context.data_unchecked::<Arc<IdentityService>>()
}

#[Object]
impl Query {
    #[graphql(entity)]
    async fn find_user_by_id(&self, context: &Context<'_>, id: i32) -> Result<User> {
        if context_caller_pure(context)? != id {
            return Err(Fault::Unauthenticated.into());
        }
        Ok(user_pure(service_pure(context).user(id).await?))
    }

    async fn me(&self, context: &Context<'_>) -> Result<User> {
        Ok(user_pure(
            service_pure(context)
                .user(context_caller_pure(context)?)
                .await?,
        ))
    }

    async fn current_date(&self, context: &Context<'_>) -> Result<DateScalar> {
        Ok(DateScalar(
            service_pure(context)
                .today(context_caller_pure(context)?)
                .await?,
        ))
    }

    async fn timezones(&self, context: &Context<'_>) -> Result<Vec<String>> {
        context_caller_pure(context)?;
        Ok(timezone_names_pure())
    }

    async fn export_data(&self, context: &Context<'_>) -> Result<Json<ExportFile>> {
        Ok(Json(
            service_pure(context)
                .export(context_caller_pure(context)?)
                .await?,
        ))
    }
}

#[Object]
impl Mutation {
    async fn register(
        &self,
        context: &Context<'_>,
        email: String,
        password: String,
        timezone: Option<String>,
    ) -> Result<RegistrationPayload> {
        let email = service_pure(context)
            .register(email, password, timezone)
            .await?;
        Ok(RegistrationPayload {
            message: messages::REGISTERED.to_owned(),
            email,
        })
    }

    async fn login(
        &self,
        context: &Context<'_>,
        email: String,
        password: String,
    ) -> Result<AuthPayload> {
        let login = service_pure(context).login(email, password).await?;
        Ok(AuthPayload {
            token: login.token,
            user: user_pure(login.user),
        })
    }

    async fn request_password_reset(
        &self,
        context: &Context<'_>,
        email: String,
    ) -> Result<MessageResult> {
        service_pure(context).request_reset(&email).await?;
        Ok(message_pure(messages::RESET_REQUESTED))
    }

    async fn reset_password(
        &self,
        context: &Context<'_>,
        token: String,
        new_password: String,
    ) -> Result<MessageResult> {
        service_pure(context)
            .reset_password(&token, new_password)
            .await?;
        Ok(message_pure(messages::PASSWORD_RESET))
    }

    async fn verify_email(&self, context: &Context<'_>, token: String) -> Result<MessageResult> {
        service_pure(context).verify_email(&token).await?;
        Ok(message_pure(messages::EMAIL_VERIFIED))
    }

    async fn update_timezone(&self, context: &Context<'_>, timezone: String) -> Result<User> {
        let user_id = context_caller_pure(context)?;
        Ok(user_pure(
            service_pure(context)
                .update_timezone(user_id, timezone)
                .await?,
        ))
    }

    async fn update_accent_color(
        &self,
        context: &Context<'_>,
        accent_color: Option<String>,
    ) -> Result<User> {
        let user_id = context_caller_pure(context)?;
        Ok(user_pure(
            service_pure(context)
                .update_accent_color(user_id, accent_color)
                .await?,
        ))
    }

    async fn import_data(
        &self,
        context: &Context<'_>,
        format: ImportFormat,
        data: Json<serde_json::Value>,
    ) -> Result<ImportResult> {
        let user_id = context_caller_pure(context)?;
        let outcome = service_pure(context)
            .import(user_id, format.into(), data.0)
            .await?;
        Ok(outcome_pure(outcome))
    }
}
