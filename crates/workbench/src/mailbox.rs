use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::net::TcpListener;

const EMAILS_MAX: usize = 10_000;
pub const REJECTED_MARKER: &str = "undeliverable";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Email {
    pub from: String,
    pub to: Vec<String>,
    pub subject: String,
    pub html: String,
}

#[derive(Deserialize)]
struct Recipient {
    to: String,
}

type Emails = Arc<Mutex<VecDeque<Email>>>;

async fn accept(
    State(emails): State<Emails>,
    headers: HeaderMap,
    Json(email): Json<Email>,
) -> (StatusCode, Json<serde_json::Value>) {
    if !headers.contains_key("authorization") {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "message": "no key" })),
        );
    }
    if email
        .to
        .iter()
        .any(|address| address.contains(REJECTED_MARKER))
    {
        let body = serde_json::json!({ "message": "secret upstream detail" });
        return (StatusCode::UNPROCESSABLE_ENTITY, Json(body));
    }
    let mut emails = emails.lock().unwrap_or_else(PoisonError::into_inner);
    if emails.len() == EMAILS_MAX {
        emails.pop_front();
    }
    emails.push_back(email);
    (
        StatusCode::OK,
        Json(serde_json::json!({ "id": emails.len().to_string() })),
    )
}

async fn list(
    State(emails): State<Emails>,
    Query(recipient): Query<Recipient>,
) -> Json<Vec<Email>> {
    let emails = emails.lock().unwrap_or_else(PoisonError::into_inner);
    Json(
        emails
            .iter()
            .filter(|email| email.to.contains(&recipient.to))
            .cloned()
            .collect(),
    )
}

pub async fn serve(address: &str) {
    let router = Router::new()
        .route("/emails", post(accept).get(list))
        .route("/health", get(|| async { "ok" }))
        .with_state(Emails::default());
    let listener = TcpListener::bind(address)
        .await
        .expect("the mailbox address is free");
    axum::serve(listener, router)
        .await
        .expect("the mailbox serves");
}
