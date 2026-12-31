use chrono::Datelike;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, Session, texts_pure};
use crate::listener::Listener;

fn change_pure(routine: &Value, action: &str) -> (&'static str, Value) {
    (
        "ROUTINE_CHANGED",
        json!({ "routineId": routine["id"], "action": action }),
    )
}

async fn add_step(session: &Session, routine: &Value, text: &str) -> Value {
    let arguments = json!({ "routineId": routine["id"], "text": text });
    session.ok("createRoutineStep", arguments).await
}

pub async fn routine_setup(api: Arc<Api>) {
    let session = api.user("routines").await;
    let mut events = session.listen("routineEvents").await;
    let routine = session
        .ok("createRoutine", json!({ "name": "Morning" }))
        .await;
    assert!(routine["stepCount"] == 0);
    events
        .expect(&[change_pure(&routine, "ROUTINE_CREATED")])
        .await;
    let renamed = json!({ "id": routine["id"], "name": "Dawn" });
    session.ok("updateRoutineName", renamed).await;
    let wash = add_step(&session, &routine, "wash").await;
    let arguments = json!({
        "routineId": routine["id"], "text": "wake", "notes": "slowly", "position": 1,
    });
    let wake = session.ok("createRoutineStep", arguments).await;
    let expected = json!({ "id": wake["id"], "text": "wake", "notes": "slowly", "position": 1 });
    assert!(wake == expected, "{wake}");
    let of = |extra: Value| {
        let mut arguments = json!({ "routineId": routine["id"], "stepId": wash["id"] });
        let fields = arguments.as_object_mut().expect("an object");
        fields.extend(extra.as_object().expect("an object").clone());
        arguments
    };
    session
        .ok("updateRoutineStepText", of(json!({ "text": "shower" })))
        .await;
    session
        .ok("updateRoutineStepNotes", of(json!({ "notes": "cold" })))
        .await;
    let moved = session
        .ok("updateRoutineStepPosition", of(json!({ "position": 0 })))
        .await;
    let expected = json!({ "id": wash["id"], "text": "shower", "notes": "cold", "position": 1 });
    assert!(moved == expected, "{moved}");
    let schedules = json!([{ "dayOfWeek": 6 }, { "dayOfWeek": 0, "promptTime": "07:30" }]);
    let arguments = json!({ "routineId": routine["id"], "schedules": schedules });
    session.ok("setRoutineSchedules", arguments).await;
    let updated = change_pure(&routine, "ROUTINE_UPDATED");
    let seven: Vec<(&str, Value)> = (0..7).map(|_| updated.clone()).collect();
    events.expect(&seven).await;
    let detail = session.ok("routine", json!({ "id": routine["id"] })).await;
    assert!(detail["name"] == "Dawn");
    let steps = detail["steps"].as_array().expect("a list");
    assert!(texts_pure(steps, "text") == ["shower", "wake"]);
    assert!(detail["schedules"][0]["dayOfWeek"] == 0);
    assert!(detail["schedules"][0]["promptTime"] == "07:30:00");
    assert!(detail["schedules"][1]["promptTime"].is_null());
    let removed = session.ok("deleteRoutineStep", of(json!({}))).await;
    assert!(removed == json!({ "message": "Step deleted successfully" }));
    let cleared = json!({ "routineId": routine["id"], "schedules": null });
    assert!(session.ok("setRoutineSchedules", cleared).await == json!([]));
    let summaries = session.ok("routines", json!({})).await;
    assert!(summaries == json!([{ "id": routine["id"], "name": "Dawn", "stepCount": 1 }]));
    let removed = session
        .ok("deleteRoutine", json!({ "id": routine["id"] }))
        .await;
    assert!(removed == json!({ "message": "Routine deleted successfully" }));
    let deleted = change_pure(&routine, "ROUTINE_DELETED");
    events.expect(&[updated.clone(), updated, deleted]).await;
}

pub async fn executions(api: Arc<Api>) {
    let session = api.user("executions").await;
    let mut events = session.listen("routineEvents").await;
    let routine = session
        .ok("createRoutine", json!({ "name": "Evening" }))
        .await;
    let tea = add_step(&session, &routine, "tea").await;
    let read = add_step(&session, &routine, "read").await;
    let updated = change_pure(&routine, "ROUTINE_UPDATED");
    let created = change_pure(&routine, "ROUTINE_CREATED");
    events.expect(&[created, updated.clone(), updated]).await;
    let of = json!({ "routineId": routine["id"] });
    assert!(
        session
            .ok("activeRoutineExecution", of.clone())
            .await
            .is_null()
    );
    let starts = futures::future::join_all((0..6).map(|_| session.ok("startRoutine", of.clone())));
    let starts = starts.await;
    let run = &starts[0];
    assert!(starts.iter().all(|start| start == run));
    assert!(run["status"] == "IN_PROGRESS" && run["totalSteps"] == 2);
    assert!(run["routineName"] == "Evening" && run["date"] == session.day_pure(0));
    assert!(session.ok("activeRoutineExecution", of.clone()).await == *run);
    let started = change_pure(&routine, "EXECUTION_STARTED");
    events.expect(&vec![started; starts.len()]).await;
    let mark = |step: &Value, action: &str| {
        json!({
            "completionId": run["id"], "stepId": step["id"], "action": action,
        })
    };
    let marked = session
        .ok("completeRoutineStep", mark(&tea, "COMPLETE"))
        .await;
    assert!(marked["status"] == "COMPLETED" && marked["stepText"] == "tea");
    let marked = session.ok("completeRoutineStep", mark(&read, "skip")).await;
    assert!(marked["status"] == "SKIPPED" && marked["stepPosition"] == 2);
    let finished = json!({ "completionId": run["id"] });
    let done = session.ok("finishRoutineExecution", finished.clone()).await;
    assert!(done["status"] == "COMPLETED" && done["completedAt"].is_string());
    assert!(done["completedSteps"] == 1 && done["skippedSteps"] == 1);
    let step = change_pure(&routine, "STEP_COMPLETED");
    let completed = change_pure(&routine, "EXECUTION_COMPLETED");
    events.expect(&[step.clone(), step, completed]).await;
    let message = "Routine is already finished";
    session
        .fails("abandonRoutineExecution", finished, message)
        .await;
    let message = "Cannot modify a finished routine execution";
    session
        .fails("completeRoutineStep", mark(&tea, "skip"), message)
        .await;
    let message = "Routine already completed today";
    session.fails("quickCompleteRoutine", of, message).await;
    abandoned_and_quick(&session, &routine, &mut events).await;
    analytics(&session, &routine, &tea).await;
}

async fn abandoned_and_quick(session: &Session, routine: &Value, events: &mut Listener) {
    let of = json!({ "routineId": routine["id"] });
    let run = session.ok("startRoutine", of).await;
    let missing = json!({
        "completionId": run["id"], "stepId": 2_000_000_000, "action": "skip",
    });
    session
        .fails("completeRoutineStep", missing, "Step completion not found")
        .await;
    let ended = json!({ "completionId": run["id"] });
    let ended = session.ok("abandonRoutineExecution", ended).await;
    assert!(ended["status"] == "ABANDONED" && ended["completedAt"].is_string());
    let started = change_pure(routine, "EXECUTION_STARTED");
    events
        .expect(&[started, change_pure(routine, "EXECUTION_ABANDONED")])
        .await;
    let quick = session
        .ok("createRoutine", json!({ "name": "Quick" }))
        .await;
    let one = add_step(session, &quick, "one").await;
    add_step(session, &quick, "two").await;
    let arguments = json!({ "routineId": quick["id"], "completedStepIds": [one["id"]] });
    let done = session.ok("quickCompleteRoutine", arguments).await;
    let steps = done["stepCompletions"].as_array().expect("a list");
    assert!(texts_pure(steps, "status") == ["COMPLETED", "SKIPPED"]);
}

async fn analytics(session: &Session, routine: &Value, tea: &Value) {
    let range = |first: i64, last: i64| {
        json!({
            "routineId": routine["id"], "startDate": session.day_pure(first),
            "endDate": session.day_pure(last),
        })
    };
    let report = session.ok("routineAnalytics", range(-3, 0)).await;
    assert!(
        report["calendarData"] == json!({ session.day_pure(0): "COMPLETED" }),
        "{report}"
    );
    assert!(report["currentStreak"] == 1 && report["longestStreak"] == 1);
    assert!(report["completionRate"] == 25.0);
    assert!(report["totalCompletions"] == 1 && report["totalAbandoned"] == 1);
    assert!(report["stepAnalytics"][0]["stepId"] == tea["id"]);
    assert!(report["stepAnalytics"][0]["completionRate"] == 100.0);
    let history = session.ok("routineHistory", range(-1, 0)).await;
    let history = history.as_array().expect("a list");
    assert!(texts_pure(history, "status") == ["COMPLETED", "ABANDONED"]);
    assert!(session.ok("routineHistory", range(-9, -1)).await == json!([]));
    session.ok("routineHistory", range(-365, 0)).await;
    let message = "Date range must be at most 366 days";
    session
        .fails("routineHistory", range(-366, 0), message)
        .await;
    session
        .fails("routineAnalytics", range(-366, 0), message)
        .await;
    let message = "End date must not be before start date";
    session
        .fails("routineAnalytics", range(0, -1), message)
        .await;
}

pub async fn prompts(api: Arc<Api>) {
    let session = api.user("prompts").await;
    let weekday = session.today.weekday().num_days_from_sunday();
    let mut routines = Vec::new();
    for name in ["dismissed", "done", "pending", "timeless", "tomorrow"] {
        let routine = session.ok("createRoutine", json!({ "name": name })).await;
        let day = if name == "tomorrow" {
            (weekday + 1) % 7
        } else {
            weekday
        };
        let time = (name != "timeless").then_some("06:05:00");
        let schedules = json!([{ "dayOfWeek": day, "promptTime": time }]);
        let arguments = json!({ "routineId": routine["id"], "schedules": schedules });
        session.ok("setRoutineSchedules", arguments).await;
        routines.push(routine);
    }
    let mut events = session.listen("routineEvents").await;
    let dismiss = json!({ "routineId": routines[0]["id"] });
    for _ in 0..2 {
        let reply = session.ok("dismissRoutinePrompt", dismiss.clone()).await;
        assert!(reply == json!({ "message": "Prompt dismissed" }));
    }
    let dismissed = change_pure(&routines[0], "PROMPT_DISMISSED");
    events.expect(&[dismissed.clone(), dismissed]).await;
    session
        .ok(
            "quickCompleteRoutine",
            json!({ "routineId": routines[1]["id"] }),
        )
        .await;
    let pending = session.ok("pendingRoutinePrompts", json!({})).await;
    let expected = json!([{
        "routineId": routines[2]["id"], "routineName": "pending", "stepCount": 0,
        "scheduledTime": "06:05:00",
    }]);
    assert!(pending == expected, "{pending}");
}

pub async fn refusals(api: Arc<Api>) {
    let session = api.user("routinerefusals").await;
    let routine = session.ok("createRoutine", json!({ "name": "one" })).await;
    let other = session.ok("createRoutine", json!({ "name": "two" })).await;
    let step = add_step(&session, &routine, "step").await;
    let missing = 2_000_000_000;
    let name = |name: &str| json!({ "name": name });
    session
        .fails("createRoutine", name(" "), "Name is required")
        .await;
    let long = "Name must be at most 255 characters";
    session
        .fails("createRoutine", name(&"n".repeat(256)), long)
        .await;
    let taken = "A routine with this name already exists";
    session.fails("createRoutine", name("one"), taken).await;
    session
        .fails("routine", json!({ "id": missing }), "Routine not found")
        .await;
    let create = |text: &str, notes: &str| {
        json!({
            "routineId": routine["id"], "text": text, "notes": notes,
        })
    };
    session
        .fails("createRoutineStep", create("", ""), "Text is required")
        .await;
    let long = "Text must be at most 500 characters";
    session
        .fails("createRoutineStep", create(&"t".repeat(501), ""), long)
        .await;
    let long = "Notes must be at most 10000 characters";
    session
        .fails("createRoutineStep", create("t", &"n".repeat(10_001)), long)
        .await;
    step_refusals(&session, &routine, &other, &step).await;
}

async fn step_refusals(session: &Session, routine: &Value, other: &Value, step: &Value) {
    let missing = 2_000_000_000;
    let elsewhere = json!({ "routineId": other["id"], "stepId": step["id"] });
    let message = "Step does not belong to this routine";
    session.fails("deleteRoutineStep", elsewhere, message).await;
    let unknown = json!({ "routineId": routine["id"], "stepId": missing });
    session
        .fails("deleteRoutineStep", unknown, "Step not found")
        .await;
    for (position, message) in [
        (-1, "Position must be non-negative"),
        (1, "Position is out of range"),
    ] {
        let arguments = json!({
            "routineId": routine["id"], "stepId": step["id"], "position": position,
        });
        session
            .fails("updateRoutineStepPosition", arguments, message)
            .await;
    }
    for (days, message) in [
        (
            [7, 1],
            "Day of week must be between 0 (Sunday) and 6 (Saturday)",
        ),
        ([1, 1], "Day of week must not repeat"),
    ] {
        let schedules = days.map(|day| json!({ "dayOfWeek": day }));
        let arguments = json!({ "routineId": routine["id"], "schedules": schedules });
        session
            .fails("setRoutineSchedules", arguments, message)
            .await;
    }
    let of = json!({ "routineId": routine["id"] });
    let run = session.ok("startRoutine", of).await;
    for (action, message) in [
        (" ", "Action is required"),
        ("finish", "Invalid action. Use 'complete' or 'skip'"),
    ] {
        let arguments = json!({
            "completionId": run["id"], "stepId": step["id"], "action": action,
        });
        session
            .fails("completeRoutineStep", arguments, message)
            .await;
    }
    let unknown = json!({ "completionId": missing });
    session
        .fails("finishRoutineExecution", unknown, "Completion not found")
        .await;
}
