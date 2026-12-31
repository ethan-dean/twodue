use async_graphql::http::ALL_WEBSOCKET_PROTOCOLS;
use async_graphql::{
    Context, Data, Error, ErrorExtensions, InputValueError, InputValueResult, ObjectType, Response,
    SDLExportOptions, Scalar, ScalarType, Schema, SubscriptionType, Value,
};
use async_graphql_axum::{GraphQLProtocol, GraphQLRequest, GraphQLResponse, GraphQLWebSocket};
use axum::Router;
use axum::extract::{DefaultBodyLimit, State, WebSocketUpgrade};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use chrono::{DateTime, NaiveDate, NaiveTime, SecondsFormat, Timelike, Utc};
use futures::StreamExt;

use crate::fault::{Fault, code_pure, public_message_pure};
use crate::socket::TimedSink;
use crate::version::Edit;

pub const USER_HEADER: &str = "x-user-id";
pub const REQUEST_BYTES_MAX: u32 = 12_000_000;
const SOCKET_MESSAGE_BYTES_MAX: usize = 64 * 1024;
const DEPTH_MAX: usize = 12;
const COMPLEXITY_MAX: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caller(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateScalar(pub NaiveDate);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTimeScalar(pub DateTime<Utc>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeScalar(pub NaiveTime);

#[Scalar(name = "Date")]
impl ScalarType for DateScalar {
    fn parse(value: Value) -> InputValueResult<Self> {
        match &value {
            Value::String(text) => parse_date_pure(text)
                .map(Self)
                .ok_or_else(|| InputValueError::custom(BAD_DATE)),
            _ => Err(InputValueError::expected_type(value)),
        }
    }

    fn to_value(&self) -> Value {
        Value::String(self.0.format("%Y-%m-%d").to_string())
    }
}

#[Scalar(name = "DateTime")]
impl ScalarType for DateTimeScalar {
    fn parse(value: Value) -> InputValueResult<Self> {
        match &value {
            Value::String(text) => match DateTime::parse_from_rfc3339(text) {
                Ok(time) => Ok(Self(time.with_timezone(&Utc))),
                Err(_) => Err(InputValueError::custom("DateTime must be RFC 3339")),
            },
            _ => Err(InputValueError::expected_type(value)),
        }
    }

    fn to_value(&self) -> Value {
        Value::String(format_instant_pure(self.0))
    }
}

#[Scalar(name = "Time")]
impl ScalarType for TimeScalar {
    fn parse(value: Value) -> InputValueResult<Self> {
        match &value {
            Value::String(text) => parse_time_pure(text)
                .map(Self)
                .ok_or_else(|| InputValueError::custom(BAD_TIME)),
            _ => Err(InputValueError::expected_type(value)),
        }
    }

    fn to_value(&self) -> Value {
        Value::String(self.0.format("%H:%M:%S").to_string())
    }
}

const BAD_DATE: &str = "Date must be YYYY-MM-DD";
const BAD_TIME: &str = "Time must be HH:mm or HH:mm:ss";
const DATE_YEAR_MIN: i32 = 1900;
const DATE_YEAR_MAX: i32 = 9999;

pub fn parse_date_pure(text: &str) -> Option<NaiveDate> {
    if text.len() != "YYYY-MM-DD".len() {
        return None;
    }
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    let year = chrono::Datelike::year(&date);
    (DATE_YEAR_MIN..=DATE_YEAR_MAX)
        .contains(&year)
        .then_some(date)
}

pub fn parse_time_pure(text: &str) -> Option<NaiveTime> {
    ["%H:%M", "%H:%M:%S", "%H:%M:%S%.f"]
        .iter()
        .find_map(|format| NaiveTime::parse_from_str(text, format).ok())
        .and_then(|time| time.with_nanosecond(0))
}

pub fn format_instant_pure(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

pub fn context_caller_pure(context: &Context<'_>) -> Result<i32, Fault> {
    match context.data_opt::<Caller>() {
        Some(Caller(user_id)) => Ok(*user_id),
        None => Err(Fault::Unauthenticated),
    }
}

pub fn context_edit_pure(context: &Context<'_>, version: i32) -> Result<Edit, Fault> {
    let user_id = context_caller_pure(context)?;
    Ok(Edit { user_id, version })
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        if let Fault::Internal(cause) = &fault {
            tracing::debug!(%cause, "request failed");
        }
        let code = code_pure(&fault);
        Error::new(public_message_pure(&fault))
            .extend_with(|_, extensions| extensions.set("code", code))
    }
}

pub fn caller_pure(value: Option<&str>) -> Option<Caller> {
    value?
        .parse::<i32>()
        .ok()
        .filter(|user_id| *user_id > 0)
        .map(Caller)
}

pub fn with_codes_pure(mut response: Response) -> Response {
    for error in &mut response.errors {
        let extensions = error.extensions.get_or_insert_default();
        if extensions.get("code").is_none() {
            extensions.set("code", code_pure(&Fault::rejected_pure("")));
        }
    }
    response
}

pub fn build<Query, Mutation, Subscription>(
    query: Query,
    mutation: Mutation,
    subscription: Subscription,
) -> async_graphql::SchemaBuilder<Query, Mutation, Subscription>
where
    Query: ObjectType + 'static,
    Mutation: ObjectType + 'static,
    Subscription: SubscriptionType + 'static,
{
    Schema::build(query, mutation, subscription)
        .enable_federation()
        .enable_subscription_in_federation()
        .limit_depth(DEPTH_MAX)
        .limit_complexity(COMPLEXITY_MAX)
        .disable_suggestions()
}

async fn answer<Query, Mutation, Subscription>(
    State(schema): State<Schema<Query, Mutation, Subscription>>,
    headers: HeaderMap,
    request: GraphQLRequest,
) -> GraphQLResponse
where
    Query: ObjectType + 'static,
    Mutation: ObjectType + 'static,
    Subscription: SubscriptionType + 'static,
{
    let mut request = request.into_inner();
    let header = headers
        .get(USER_HEADER)
        .and_then(|value| value.to_str().ok());
    if let Some(caller) = caller_pure(header) {
        request = request.data(caller);
    }
    metrics::counter!("graphql_requests").increment(1);
    with_codes_pure(schema.execute(request).await).into()
}

async fn connect<Query, Mutation, Subscription>(
    State(schema): State<Schema<Query, Mutation, Subscription>>,
    protocol: GraphQLProtocol,
    upgrade: WebSocketUpgrade,
) -> axum::response::Response
where
    Query: ObjectType + 'static,
    Mutation: ObjectType + 'static,
    Subscription: SubscriptionType + 'static,
{
    upgrade
        .max_message_size(SOCKET_MESSAGE_BYTES_MAX)
        .max_frame_size(SOCKET_MESSAGE_BYTES_MAX)
        .protocols(ALL_WEBSOCKET_PROTOCOLS)
        .on_upgrade(move |socket| {
            let (sink, stream) = socket.split();
            GraphQLWebSocket::new_with_pair(TimedSink::new(sink), stream, schema, protocol)
                .on_connection_init(|payload: serde_json::Value| async move {
                    let mut data = Data::default();
                    let value = payload.get(USER_HEADER).and_then(|value| value.as_str());
                    if let Some(caller) = caller_pure(value) {
                        data.insert(caller);
                    }
                    Ok(data)
                })
                .serve()
        })
}

pub fn router<Query, Mutation, Subscription>(
    schema: Schema<Query, Mutation, Subscription>,
) -> Router
where
    Query: ObjectType + 'static,
    Mutation: ObjectType + 'static,
    Subscription: SubscriptionType + 'static,
{
    let body_bytes_max = usize::try_from(REQUEST_BYTES_MAX).expect("limit fits in usize");
    let sdl = schema.sdl_with_options(SDLExportOptions::new().federation());
    Router::new()
        .route("/graphql", post(answer::<Query, Mutation, Subscription>))
        .route("/ws", get(connect::<Query, Mutation, Subscription>))
        .with_state(schema)
        .route("/schema", get(move || async move { sdl }))
        .layer(DefaultBodyLimit::max(body_bytes_max))
}
