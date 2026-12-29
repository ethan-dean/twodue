use serde_json::json;
use std::sync::Arc;

use crate::api::{Api, PASSWORD, Problem, Session, now, token_pure};

async fn refused(api: &Api, operation: &str, arguments: serde_json::Value, message: &str) {
    let outcome = api.call(None, operation, arguments).await;
    let expected = Problem {
        message: message.to_owned(),
        code: "BAD_REQUEST".to_owned(),
    };
    assert!(outcome == Err(expected), "{operation}: {outcome:?}");
}

pub const PASSWORD_RULES: [(&str, &str); 5] = [
    ("", "Password is required"),
    ("Sh0rt!", "Password must be at least 8 characters long"),
    (
        "nouppercase1!",
        "Password must contain at least one uppercase letter",
    ),
    ("NoDigits!", "Password must contain at least one number"),
    (
        "NoSpecial1",
        "Password must contain at least one special character",
    ),
];

pub async fn registration(api: Arc<Api>) {
    let email = api.new_email("Register");
    let arguments = |email: &str, password: &str| json!({ "email": email, "password": password });
    refused(
        &api,
        "register",
        arguments("", PASSWORD),
        "Email is required",
    )
    .await;
    refused(
        &api,
        "register",
        arguments("nobody", PASSWORD),
        "Email must be valid",
    )
    .await;
    for (password, message) in PASSWORD_RULES {
        refused(&api, "register", arguments(&email, password), message).await;
    }
    let unknown = json!({ "email": email, "password": PASSWORD, "timezone": "Mars/Base" });
    refused(&api, "register", unknown, "Invalid timezone").await;
    let rejected = arguments("undeliverable@example.com", PASSWORD);
    let message = "Failed to send email: the address was not accepted";
    refused(&api, "register", rejected, message).await;
    let count = "SELECT count(*) FROM users WHERE email_key = 'undeliverable@example.com'";
    assert!(api.sql("identity", count).trim() == "0");
    let reply = api
        .call(None, "register", arguments(&email, PASSWORD))
        .await;
    let message = "Registration successful. Please check your email to verify your account.";
    assert!(
        reply == Ok(json!({ "message": message, "email": email })),
        "{reply:?}"
    );
    let taken = arguments(&email.to_uppercase(), PASSWORD);
    refused(&api, "register", taken, "Email already exists").await;
    verification(&api, &email).await;
}

async fn verification(api: &Arc<Api>, email: &str) {
    let mail = api.wait_for_emails(email, 1).await.remove(0);
    assert!(mail["subject"] == "Verify your ToDue email address");
    assert!(mail["from"] == "ToDue <noreply@ethandean.dev>");
    let html = mail["html"].as_str().expect("a body");
    assert!(html.contains("http://localhost:5173/verify-email?token="));
    assert!(html.contains("24 hours"));
    let login = json!({ "email": email, "password": PASSWORD });
    let message = "Email not verified. Please check your inbox for verification email.";
    refused(api, "login", login.clone(), message).await;
    refused(
        api,
        "verifyEmail",
        json!({ "token": " " }),
        "Token is required",
    )
    .await;
    let invalid = "This verification link is invalid or has already been used. \
         If you already verified your email, you can login now.";
    refused(api, "verifyEmail", json!({ "token": "unknown" }), invalid).await;
    let link = json!({ "token": token_pure(&mail) });
    let (first, second) = tokio::join!(
        api.call(None, "verifyEmail", link.clone()),
        api.call(None, "verifyEmail", link.clone()),
    );
    assert!(first.is_ok() != second.is_ok(), "{first:?} {second:?}");
    let verified = first.or(second).expect("one of them worked");
    assert!(verified == json!({ "message": "Email verified successfully" }));
    refused(api, "verifyEmail", link, invalid).await;
    let reply = api.call(None, "login", login).await.expect("login works");
    assert!(reply["user"]["email"] == email);
    assert!(reply["user"]["timezone"] == "UTC");
    assert!(reply["user"]["lastRolloverDate"].is_null());
}

pub async fn aged_links(api: Arc<Api>) {
    let email = api.new_email("aged");
    api.register(&email, "UTC").await;
    let token = token_pure(&api.wait_for_emails(&email, 1).await[0]);
    let of_user = format!("user_id = (SELECT id FROM users WHERE email = '{email}')");
    let expiry = format!(
        "SELECT expires_at BETWEEN now() + interval '23 hours 58 minutes' \
         AND now() + interval '24 hours' FROM verification_tokens WHERE {of_user}"
    );
    assert!(api.sql("identity", &expiry).trim() == "t");
    let verify = format!("UPDATE users SET is_verified = true WHERE email = '{email}'");
    api.sql("identity", &verify);
    let message = "Your email is already verified. You can login now.";
    refused(&api, "verifyEmail", json!({ "token": token }), message).await;
    let age = "SET expires_at = now() - interval '1 second' WHERE";
    api.sql(
        "identity",
        &format!("UPDATE verification_tokens {age} {of_user}"),
    );
    let message = "Verification token has expired";
    refused(&api, "verifyEmail", json!({ "token": token }), message).await;
    let session = api.user("agedreset").await;
    let of_user = format!("user_id = {}", session.user_id);
    let token = request_reset(&session, 2).await;
    api.sql("identity", &format!("UPDATE reset_tokens {age} {of_user}"));
    let reset = json!({ "token": token, "newPassword": "An0ther_one" });
    refused(&api, "resetPassword", reset, "Token has expired").await;
}

async fn request_reset(session: &Session, emails: usize) -> String {
    let api = &session.api;
    let arguments = json!({ "email": session.email.to_uppercase() });
    let reply = api.call(None, "requestPasswordReset", arguments).await;
    let expected = json!({ "message": "Password reset token generated" });
    assert!(reply == Ok(expected), "{reply:?}");
    let mails = api.wait_for_emails(&session.email, emails).await;
    let mail = mails.last().expect("the reset email arrived");
    assert!(mail["subject"] == "Reset your ToDue password");
    let html = mail["html"].as_str().expect("a body");
    assert!(html.contains("http://localhost:5173/reset-password?token="));
    token_pure(mail)
}

pub async fn password_reset(api: Arc<Api>) {
    let session = api.user("reset").await;
    let stranger = json!({ "email": "stranger@example.com" });
    let reply = api.call(None, "requestPasswordReset", stranger).await;
    assert!(reply == Ok(json!({ "message": "Password reset token generated" })));
    refused(
        &api,
        "requestPasswordReset",
        json!({ "email": "" }),
        "Email is required",
    )
    .await;
    let old = request_reset(&session, 2).await;
    let token = request_reset(&session, 3).await;
    let stored = "SELECT count(*) FROM reset_tokens WHERE encode(token_hash, 'hex') =";
    assert!(api.sql("identity", &format!("{stored} '{token}'")).trim() == "0");
    let reset = |token: &str, password: &str| json!({ "token": token, "newPassword": password });
    let password = "An0ther_one";
    refused(
        &api,
        "resetPassword",
        reset("", password),
        "Token is required",
    )
    .await;
    refused(
        &api,
        "resetPassword",
        reset(&token, ""),
        "New password is required",
    )
    .await;
    refused(
        &api,
        "resetPassword",
        reset(&old, password),
        "Invalid or expired token",
    )
    .await;
    for (password, message) in &PASSWORD_RULES[1..] {
        refused(&api, "resetPassword", reset(&token, password), message).await;
    }
    let (first, second) = tokio::join!(
        api.call(None, "resetPassword", reset(&token, password)),
        api.call(None, "resetPassword", reset(&token, password)),
    );
    assert!(first.is_ok() != second.is_ok(), "{first:?} {second:?}");
    let done = first.or(second).expect("one of them worked");
    assert!(done == json!({ "message": "Password reset successful" }));
    let login = |password: &str| json!({ "email": session.email, "password": password });
    refused(&api, "login", login(PASSWORD), "Invalid email or password").await;
    refused(&api, "login", login(""), "Password is required").await;
    let reply = api.call(None, "login", login(password)).await;
    assert!(reply.is_ok());
    session.ok("me", json!({})).await;
    assert!(api.emails("stranger@example.com").await.is_empty());
}

pub async fn profile(api: Arc<Api>) {
    let session = api.user_in("profile", "Pacific/Kiritimati").await;
    let me = session.ok("me", json!({})).await;
    assert!(me["id"] == session.user_id);
    assert!(me["timezone"] == "Pacific/Kiritimati");
    assert!(me["accentColor"].is_null());
    let today = |zone: chrono_tz::Tz| now().with_timezone(&zone).date_naive().to_string();
    let shown = session.ok("currentDate", json!({})).await;
    assert!(shown == today(chrono_tz::Pacific::Kiritimati));
    let zones = session.ok("timezones", json!({})).await;
    let zones: Vec<&str> = zones
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|zone| zone.as_str())
        .collect();
    assert!(zones.is_sorted());
    assert!(zones.iter().all(|zone| zone.contains('/')));
    assert!(zones.contains(&"America/New_York"));
    let moved = json!({ "timezone": "Pacific/Pago_Pago" });
    let user = session.ok("updateTimezone", moved).await;
    assert!(user["timezone"] == "Pacific/Pago_Pago");
    let shown = session.ok("currentDate", json!({})).await;
    assert!(shown == today(chrono_tz::Pacific::Pago_Pago));
    let unknown = json!({ "timezone": "pacific/pago_pago" });
    session
        .fails("updateTimezone", unknown, "Invalid timezone")
        .await;
    let colored = json!({ "accentColor": "#4CAF50" });
    let user = session.ok("updateAccentColor", colored).await;
    assert!(user["accentColor"] == "#4CAF50");
    let message = "Invalid accent color format. Must be a hex color like #4CAF50";
    let wrong = json!({ "accentColor": "red" });
    session.fails("updateAccentColor", wrong, message).await;
    let cleared = json!({ "accentColor": null });
    let user = session.ok("updateAccentColor", cleared).await;
    assert!(user["accentColor"].is_null());
    let hash = format!(
        "SELECT password_hash FROM users WHERE id = {}",
        session.user_id
    );
    assert!(api.sql("identity", &hash).starts_with("$argon2id$"));
}

pub async fn simultaneous_registration(api: Arc<Api>) {
    let email = api.new_email("twin");
    let arguments = json!({ "email": email, "password": PASSWORD });
    let calls = (0..6).map(|_| api.call(None, "register", arguments.clone()));
    let outcomes = futures::future::join_all(calls).await;
    let accepted = outcomes.iter().filter(|outcome| outcome.is_ok()).count();
    assert!(accepted == 1, "{outcomes:?}");
    for problem in outcomes.into_iter().filter_map(Result::err) {
        assert!(problem.message == "Email already exists", "{problem:?}");
    }
    assert!(api.emails(&email).await.len() == 1);
}

pub async fn timezone_reaches_services(api: Arc<Api>) {
    let session = api.user_in("traveller", "Pacific/Pago_Pago").await;
    let west = now()
        .with_timezone(&chrono_tz::Pacific::Pago_Pago)
        .date_naive();
    let east = now()
        .with_timezone(&chrono_tz::Pacific::Kiritimati)
        .date_naive();
    assert!(west < east);
    let arguments = json!({ "text": "stretch every day", "assignedDate": "2024-01-01" });
    session.ok("createTodo", arguments).await;
    let before = session
        .ok("todos", json!({ "date": west.to_string() }))
        .await;
    assert!(
        before.as_array().is_some_and(|todos| todos.len() == 1),
        "{before}"
    );
    let moved = json!({ "timezone": "Pacific/Kiritimati" });
    session.ok("updateTimezone", moved).await;
    let arguments = json!({ "date": west.to_string() });
    for _ in 0..100 {
        session
            .ok("todos", json!({ "date": east.to_string() }))
            .await;
        if session.ok("todos", arguments.clone()).await == json!([]) {
            return;
        }
        crate::api::pause(crate::api::POLL_DELAY).await;
    }
    panic!("todos never learned the new timezone");
}
