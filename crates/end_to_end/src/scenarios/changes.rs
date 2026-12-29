use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, PASSWORD, texts_pure};

pub async fn monthly_and_yearly_include_their_start(api: Arc<Api>) {
    let session = api.user("change").await;
    for (text, date) in [
        ("rent every month", "2033-01-31"),
        ("tax every year", "2034-04-05"),
    ] {
        let arguments = json!({ "text": text, "assignedDate": date });
        session.ok("createTodo", arguments).await;
        let todos = session.ok("todos", json!({ "date": date })).await;
        assert!(
            todos.as_array().is_some_and(|todos| todos.len() == 1),
            "{todos}"
        );
    }
}

pub async fn past_recurring_todo_starts_on_its_date(api: Arc<Api>) {
    let session = api.user("change").await;
    let todo = session.add_todo("walk every week", -7).await;
    assert!(todo["isVirtual"] == false && todo["id"].is_i64());
    assert!(todo["assignedDate"] == session.day_pure(-7));
    assert!(todo["instanceDate"] == session.day_pure(-7));
    assert!(texts_pure(&session.todos(-7).await, "text") == ["walk"]);
}

pub async fn moved_todo_goes_after_the_unfinished(api: Arc<Api>) {
    let session = api.user("change").await;
    session.add_todo("waiting", 1).await;
    let done = session.add_todo("done", 1).await;
    session
        .ok("completeTodo", json!({ "id": done["id"] }))
        .await;
    let moved = session.add_todo("moved", 0).await;
    let arguments = json!({ "id": moved["id"], "toDate": session.day_pure(1) });
    let moved = session.ok("updateTodoAssignedDate", arguments).await;
    assert!(moved["position"] == 2);
    assert!(texts_pure(&session.todos(1).await, "text") == ["waiting", "moved", "done"]);
}

pub async fn streaks_count_each_date_once(api: Arc<Api>) {
    let session = api.user("change").await;
    let routine = session
        .ok("createRoutine", json!({ "name": "twice" }))
        .await;
    let of = json!({ "routineId": routine["id"] });
    for _ in 0..2 {
        let run = session.ok("startRoutine", of.clone()).await;
        session
            .ok(
                "finishRoutineExecution",
                json!({ "completionId": run["id"] }),
            )
            .await;
    }
    let range = json!({
        "routineId": routine["id"], "startDate": session.day_pure(0),
        "endDate": session.day_pure(0),
    });
    let report = session.ok("routineAnalytics", range).await;
    assert!(report["totalCompletions"] == 2);
    assert!(report["currentStreak"] == 1 && report["longestStreak"] == 1);
}

pub async fn step_positions_stay_contiguous(api: Arc<Api>) {
    let session = api.user("change").await;
    let routine = session
        .ok("createRoutine", json!({ "name": "steps" }))
        .await;
    let mut steps = Vec::new();
    for text in ["a", "b", "c", "d"] {
        let arguments = json!({ "routineId": routine["id"], "text": text });
        steps.push(session.ok("createRoutineStep", arguments).await);
    }
    let arguments = json!({ "routineId": routine["id"], "stepId": steps[1]["id"] });
    session.ok("deleteRoutineStep", arguments).await;
    let detail = session.ok("routine", json!({ "id": routine["id"] })).await;
    let left = detail["steps"].as_array().expect("a list");
    assert!(texts_pure(left, "text") == ["a", "c", "d"]);
    assert!(
        left.iter()
            .map(|step| step["position"].clone())
            .eq((1..4).map(Value::from))
    );
}

pub async fn invalid_input_names_the_problem(api: Arc<Api>) {
    let session = api.user("change").await;
    let arguments = json!({ "text": "", "assignedDate": session.day_pure(0) });
    session
        .fails("createTodo", arguments, "Text is required")
        .await;
    session
        .fails(
            "createLaterList",
            json!({ "listName": "" }),
            "List name is required",
        )
        .await;
}

pub async fn unknown_timezones_are_rejected(api: Arc<Api>) {
    let session = api.user("change").await;
    let arguments = json!({ "timezone": "Nowhere/City" });
    session
        .fails("updateTimezone", arguments, "Invalid timezone")
        .await;
    let email = api.new_email("change");
    let arguments = json!({
        "email": email, "password": PASSWORD, "timezone": "Nowhere/City",
    });
    let problem = api.call(None, "register", arguments).await;
    assert!(problem.is_err_and(|problem| problem.message == "Invalid timezone"));
}

pub async fn reset_requests_always_succeed(api: Arc<Api>) {
    let session = api.user("change").await;
    let mut replies = Vec::new();
    for email in [session.email.as_str(), "unregistered@example.com"] {
        let arguments = json!({ "email": email });
        replies.push(api.call(None, "requestPasswordReset", arguments).await);
    }
    assert!(
        replies[0].is_ok() && replies[0] == replies[1],
        "{replies:?}"
    );
}

pub async fn inputs_are_bounded(api: Arc<Api>) {
    let session = api.user("change").await;
    let arguments = json!({ "text": "x".repeat(501), "assignedDate": session.day_pure(0) });
    let message = "Text must be at most 500 characters";
    session.fails("createTodo", arguments, message).await;
}
