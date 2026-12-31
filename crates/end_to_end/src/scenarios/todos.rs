use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, Session, texts_pure};

const CHANGED: &str = "TODOS_CHANGED";
const RECURRING: &str = "RECURRING_CHANGED";

fn day_pure(session: &Session, offset: i64) -> (&'static str, Value) {
    (CHANGED, json!({ "dates": [session.day_pure(offset)] }))
}

fn days_pure(session: &Session, from: i64, to: i64) -> (&'static str, Value) {
    let dates = [session.day_pure(from), session.day_pure(to)];
    (CHANGED, json!({ "dates": dates }))
}

fn recurring_pure() -> (&'static str, Value) {
    (RECURRING, json!({ "dates": [] }))
}

pub async fn plain_todos(api: Arc<Api>) {
    let session = api.user("plain").await;
    let mut events = session.listen("todoEvents").await;
    let first = session.add_todo("first", 0).await;
    let expected = json!({
        "id": first["id"], "text": "first", "assignedDate": session.day_pure(0),
        "instanceDate": session.day_pure(0), "position": 1, "recurringTodoId": null,
        "isCompleted": false, "completedAt": null, "isRolledOver": false, "isVirtual": false,
    });
    assert!(first == expected, "{first}");
    events.expect(&[day_pure(&session, 0)]).await;
    let arguments = json!({ "text": "second", "assignedDate": session.day_pure(0), "position": 1 });
    let second = session.ok("createTodo", arguments).await;
    assert!(second["position"] == 1);
    let renamed = json!({ "id": first["id"], "text": "renamed" });
    let renamed = session.ok("updateTodoText", renamed).await;
    assert!(renamed["text"] == "renamed");
    events
        .expect(&[day_pure(&session, 0), day_pure(&session, 0)])
        .await;
    let moved = json!({ "id": first["id"], "position": 0 });
    let moved = session.ok("updateTodoPosition", moved).await;
    assert!(moved["position"] == 1);
    let done = session
        .ok("completeTodo", json!({ "id": first["id"] }))
        .await;
    assert!(done["isCompleted"] == true && done["position"] == 2);
    assert!(
        done["completedAt"]
            .as_str()
            .is_some_and(|at| at.ends_with('Z'))
    );
    events
        .expect(&[day_pure(&session, 0), day_pure(&session, 0)])
        .await;
    let ignored = json!({ "id": first["id"], "position": 0 });
    let ignored = session.ok("updateTodoPosition", ignored).await;
    assert!(ignored["position"] == 2);
    events.expect(&[day_pure(&session, 0)]).await;
    let undone = session
        .ok("uncompleteTodo", json!({ "id": first["id"] }))
        .await;
    assert!(undone["isCompleted"] == false && undone["completedAt"].is_null());
    events.expect(&[day_pure(&session, 0)]).await;
    let postponed = json!({ "id": first["id"], "toDate": session.day_pure(2) });
    let postponed = session.ok("updateTodoAssignedDate", postponed).await;
    assert!(postponed["assignedDate"] == session.day_pure(2));
    assert!(postponed["instanceDate"] == session.day_pure(0));
    events.expect(&[days_pure(&session, 0, 2)]).await;
    let unmoved = json!({ "id": first["id"], "toDate": session.day_pure(2) });
    session.ok("updateTodoAssignedDate", unmoved).await;
    events.expect(&[day_pure(&session, 2)]).await;
    let removed = session
        .ok("deleteTodo", json!({ "id": second["id"] }))
        .await;
    assert!(removed == json!({ "message": "Todo deleted successfully" }));
    events.expect(&[day_pure(&session, 0)]).await;
    assert!(session.todos(0).await.is_empty());
}

pub async fn recurring_todos(api: Arc<Api>) {
    let session = api.user("recurring").await;
    let mut events = session.listen("todoEvents").await;
    let today = session.add_todo("Water plants EVERY day", 0).await;
    assert!(today["text"] == "Water plants");
    events.expect(&[recurring_pure()]).await;
    let later = session.add_todo("call every week", 3).await;
    assert!(later["isVirtual"] == true && later["id"].is_null() && later["position"] == 0);
    events.expect(&[recurring_pure()]).await;
    let series = &today["recurringTodoId"];
    let at = |offset: i64, extra: Value| {
        let mut arguments = json!({
            "recurringTodoId": series, "instanceDate": session.day_pure(offset),
        });
        let fields = arguments.as_object_mut().expect("an object");
        fields.extend(extra.as_object().expect("an object").clone());
        arguments
    };
    let done = session.ok("completeVirtualTodo", at(1, json!({}))).await;
    assert!(done["isCompleted"] == true && done["isVirtual"] == false);
    events.expect(&[day_pure(&session, 1)]).await;
    let text = json!({ "text": "Water garden every day" });
    let edited = session.ok("updateVirtualTodoText", at(2, text)).await;
    assert!(edited["text"] == "Water garden every day");
    assert!(edited["recurringTodoId"].is_null());
    events.expect(&[day_pure(&session, 2)]).await;
    session.add_todo("plain", 3).await;
    let position = json!({ "position": 1 });
    let moved = session
        .ok("updateVirtualTodoPosition", at(3, position))
        .await;
    assert!(moved["position"] == 2 && moved["isVirtual"] == false);
    events
        .expect(&[day_pure(&session, 3), day_pure(&session, 3)])
        .await;
    let to = json!({ "toDate": session.day_pure(5) });
    let postponed = session.ok("updateVirtualTodoAssignedDate", at(4, to)).await;
    assert!(postponed["assignedDate"] == session.day_pure(5));
    events.expect(&[days_pure(&session, 4, 5)]).await;
    let removed = session.ok("deleteVirtualTodo", at(6, json!({}))).await;
    assert!(removed == json!({ "message": "Virtual todo deleted successfully" }));
    events.expect(&[day_pure(&session, 6)]).await;
    assert!(session.todos(4).await.is_empty());
    assert!(session.todos(6).await.is_empty());
    let future = json!({ "deleteAllFuture": true });
    session.ok("deleteVirtualTodo", at(1, future)).await;
    events.expect(&[recurring_pure()]).await;
    assert!(session.todos(1).await.len() == 1);
    assert!(session.todos(7).await.is_empty());
    let all = json!({ "id": today["id"], "deleteAllFuture": true });
    session.ok("deleteTodo", all).await;
    events.expect(&[recurring_pure()]).await;
    assert!(session.todos(0).await.is_empty());
}

pub async fn text_starts_recurrence(api: Arc<Api>) {
    let session = api.user("becomes").await;
    let todo = session.add_todo("stretch", 0).await;
    let mut events = session.listen("todoEvents").await;
    let arguments = json!({ "id": todo["id"], "text": "stretch every other week" });
    let changed = session.ok("updateTodoText", arguments).await;
    assert!(changed["text"] == "stretch" && changed["recurringTodoId"].is_i64());
    events.expect(&[recurring_pure()]).await;
    assert!(session.todos(7).await.is_empty());
    assert!(texts_pure(&session.todos(14).await, "text") == ["stretch"]);
}

async fn dates_between(session: &Session, start: &str, end: &str) -> Vec<String> {
    let arguments = json!({ "startDate": start, "endDate": end });
    let todos = session.ok("todos", arguments).await;
    texts_pure(todos.as_array().expect("a list"), "assignedDate")
}

pub async fn recurrence_dates(api: Arc<Api>) {
    let cases = [
        (
            "daily every day",
            "2032-02-27",
            "2032-03-01",
            vec!["2032-02-27", "2032-02-28", "2032-02-29", "2032-03-01"],
        ),
        (
            "weekly every week",
            "2032-12-24",
            "2033-01-10",
            vec!["2032-12-24", "2032-12-31", "2033-01-07"],
        ),
        (
            "biweekly every other week",
            "2032-12-24",
            "2033-01-21",
            vec!["2032-12-24", "2033-01-07", "2033-01-21"],
        ),
        (
            "monthly every month",
            "2033-01-31",
            "2033-03-31",
            vec!["2033-01-31", "2033-02-28", "2033-03-31"],
        ),
    ];
    for (text, start, end, expected) in cases {
        let session = api.user("dates").await;
        let arguments = json!({ "text": text, "assignedDate": start });
        session.ok("createTodo", arguments).await;
        assert!(
            dates_between(&session, start, end).await == expected,
            "{text}"
        );
    }
    let session = api.user("leap").await;
    let arguments = json!({ "text": "leap every year", "assignedDate": "2032-02-29" });
    session.ok("createTodo", arguments).await;
    for (start, end, expected) in [
        ("2032-02-01", "2032-03-01", "2032-02-29"),
        ("2033-02-01", "2033-03-01", "2033-02-28"),
        ("2036-02-01", "2036-03-01", "2036-02-29"),
    ] {
        assert!(dates_between(&session, start, end).await == [expected]);
    }
}

pub async fn rollover(api: Arc<Api>) {
    let session = api.user("rollover").await;
    session.add_todo("two days ago", -2).await;
    session.add_todo("yesterday", -1).await;
    let done = session.add_todo("finished", -1).await;
    session
        .ok("completeTodo", json!({ "id": done["id"] }))
        .await;
    let series = session.add_todo("series every day", -3).await;
    session.add_todo("today", 0).await;
    let me = session.ok("me", json!({})).await;
    assert!(me["lastRolloverDate"].is_null());
    let mut events = session.listen("todoEvents").await;
    let past = json!({ "date": session.day_pure(-9) });
    let before = session.raw("todos", past.clone()).await;
    let reads = futures::future::join_all((0..12).map(|_| session.todos(0))).await;
    let expected = ["yesterday", "two days ago", "series", "today"];
    for todos in &reads {
        assert!(texts_pure(todos, "text") == expected, "{todos:?}");
        assert!(
            todos
                .iter()
                .map(|todo| todo["position"].clone())
                .eq((1..5).map(Value::from))
        );
        assert!(todos[0]["isRolledOver"] == true && todos[3]["isRolledOver"] == false);
        assert!(todos[2]["recurringTodoId"] == series["recurringTodoId"]);
    }
    events.expect(&[recurring_pure()]).await;
    events.stays_quiet().await;
    let after = session.raw("todos", past).await;
    let version = |read: Result<Value, _>| read.expect("it is read")["version"].as_i64();
    assert!(version(after) == version(before).map(|version| version + 1));
    assert!(texts_pure(&session.todos(-1).await, "text") == ["finished"]);
    assert!(session.todos(-3).await.is_empty());
    let me = session.ok("me", json!({})).await;
    assert!(me["lastRolloverDate"].is_string());
    let login = json!({ "email": session.email, "password": crate::api::PASSWORD });
    let login = api.call(None, "login", login).await.expect("login works");
    assert!(login["user"]["lastRolloverDate"] == me["lastRolloverDate"]);
}

pub async fn simultaneous_instances(api: Arc<Api>) {
    let session = api.user("race").await;
    let todo = session.add_todo("race every day", 0).await;
    let arguments = json!({
        "recurringTodoId": todo["recurringTodoId"], "instanceDate": session.day_pure(1),
        "version": 2,
    });
    let calls = (0..8).map(|_| session.raw("completeVirtualTodo", arguments.clone()));
    let replies = futures::future::join_all(calls).await;
    let mut accepted = replies.iter().filter_map(|reply| reply.as_ref().ok());
    let first = accepted.next().expect("one is accepted");
    assert!(accepted.next().is_none(), "{replies:?}");
    let mut again = arguments;
    again["version"] = json!(3);
    let again = session.raw("completeVirtualTodo", again).await;
    assert!(again.is_ok_and(|again| again["id"] == first["id"]));
    assert!(session.todos(1).await.len() == 1);
}

pub async fn refusals(api: Arc<Api>) {
    let session = api.user("refusals").await;
    let todo = session.add_todo("task", 0).await;
    let missing = 2_000_000_000;
    let id = |extra: Value| {
        let mut arguments = json!({ "id": todo["id"] });
        let fields = arguments.as_object_mut().expect("an object");
        fields.extend(extra.as_object().expect("an object").clone());
        arguments
    };
    let create = |text: &str| json!({ "text": text, "assignedDate": session.day_pure(0) });
    session
        .fails("createTodo", create("  "), "Text is required")
        .await;
    session
        .fails("createTodo", create(" every day"), "Text is required")
        .await;
    let long = "Text must be at most 500 characters";
    session
        .fails("createTodo", create(&"é".repeat(501)), long)
        .await;
    session.ok("createTodo", create(&"é".repeat(500))).await;
    let negative = "Position must be non-negative";
    session
        .fails(
            "updateTodoPosition",
            id(json!({ "position": -1 })),
            negative,
        )
        .await;
    let outside = "Position is out of range";
    session
        .fails("updateTodoPosition", id(json!({ "position": 9 })), outside)
        .await;
    let unknown = json!({ "id": missing });
    session
        .fails("completeTodo", unknown, "Todo not found")
        .await;
    let unknown = json!({ "recurringTodoId": missing, "instanceDate": session.day_pure(0) });
    session
        .fails("completeVirtualTodo", unknown, "Recurring todo not found")
        .await;
    let neither = "Either date or both startDate and endDate are required";
    session.fails("todos", json!({}), neither).await;
    session
        .fails(
            "todos",
            json!({ "startDate": session.day_pure(0) }),
            neither,
        )
        .await;
    let range =
        |days: i64| json!({ "startDate": session.day_pure(0), "endDate": session.day_pure(days) });
    session.ok("todos", range(61)).await;
    session
        .fails("todos", range(62), "Date range must be at most 62 days")
        .await;
    session
        .fails("todos", range(-1), "End date must not be before start date")
        .await;
    impossible_date(&session).await;
}

async fn impossible_date(session: &Session) {
    let bad = json!({ "text": "x", "assignedDate": "2024-02-30" });
    let problem = session
        .call("createTodo", bad)
        .await
        .expect_err("the date is wrong");
    assert!(problem.code == "BAD_REQUEST", "{problem:?}");
    assert!(
        problem.message.contains("Date must be YYYY-MM-DD"),
        "{problem:?}"
    );
}
