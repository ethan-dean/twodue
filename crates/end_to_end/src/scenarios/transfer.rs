use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, texts_pure};

const IMPORTED: &str = "Import completed successfully";
const VOLATILE: [&str; 2] = ["id", "exportedAt"];

fn without_ids_pure(value: &Value) -> Value {
    let mut result = value.clone();
    let mut pending = vec![&mut result];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(fields) => {
                VOLATILE.iter().for_each(|name| {
                    fields.remove(*name);
                });
                pending.extend(fields.values_mut());
            }
            Value::Array(items) => pending.extend(items.iter_mut()),
            _ => {}
        }
    }
    result
}

fn todue_file_pure() -> Value {
    json!({
        "version": "1.0",
        "exportedAt": "2024-05-02T10:00:00.123456Z",
        "userTimezone": "Europe/London",
        "todos": [
            {
                "id": 901, "text": "plain", "assignedDate": "2024-05-01",
                "instanceDate": "2024-04-30", "position": 1, "recurringTodoRef": null,
                "isCompleted": false, "completedAt": null, "isRolledOver": true,
            },
            {
                "id": 902, "text": "swim", "assignedDate": "2024-05-01",
                "instanceDate": "2024-05-01", "position": 2, "recurringTodoRef": 1,
                "isCompleted": true, "completedAt": "2024-05-01T09:30:00.500Z",
                "isRolledOver": false,
            },
        ],
        "recurringTodos": [
            {
                "id": 77, "exportRef": 1, "text": "swim", "recurrenceType": "WEEKLY",
                "startDate": "2024-05-01", "endDate": null,
            },
            {
                "id": 78, "exportRef": 2, "text": "rent", "recurrenceType": "MONTHLY",
                "startDate": "2024-01-31", "endDate": "2024-12-31",
            },
        ],
        "skipRecurring": [{ "recurringTodoRef": 2, "skipDate": "2024-02-29" }],
        "laterLists": [{
            "id": 5, "listName": "films",
            "todos": [
                {
                    "id": 6, "text": "Heat", "isCompleted": false, "completedAt": null,
                    "position": 1,
                },
                {
                    "id": 7, "text": "Alien", "isCompleted": true,
                    "completedAt": "2024-04-01T00:00:00Z", "position": 2,
                },
            ],
        }],
        "routines": [{
            "id": 8, "name": "morning",
            "steps": [
                { "id": 9, "text": "wake", "notes": "slowly", "position": 1 },
                { "id": 10, "text": "wash", "notes": null, "position": 2 },
            ],
            "schedules": [
                { "dayOfWeek": 0, "promptTime": null },
                { "dayOfWeek": 3, "promptTime": "07:15" },
            ],
        }],
    })
}

pub async fn todue_round_trip(api: Arc<Api>) {
    let session = api.user_in("moving", "Europe/London").await;
    let mut events = session.listen("todoEvents").await;
    let file = todue_file_pure();
    let arguments = json!({ "format": "TODUE", "data": file });
    let reply = session.ok("importData", arguments.clone()).await;
    let expected = json!({
        "success": true, "message": IMPORTED,
        "stats": {
            "todosImported": 2, "recurringTodosImported": 2, "laterListsImported": 1,
            "laterListTodosImported": 2, "routinesImported": 1, "routineStepsImported": 2,
            "skipRecurringImported": 1, "warnings": [],
        },
    });
    assert!(reply == expected, "{reply}");
    let changed = ("RECURRING_CHANGED", json!({ "dates": [] }));
    events.expect(&[changed]).await;
    let export = session.ok("exportData", json!({})).await;
    assert!(
        without_ids_pure(&export) == without_ids_pure(&file),
        "{export:#}"
    );
    assert!(
        export["exportedAt"]
            .as_str()
            .is_some_and(|at| at.ends_with('Z'))
    );
    assert!(export["todos"][0]["id"].is_i64() && export["todos"][0]["id"] != 901);
    let again = api.user_in("movingagain", "Europe/London").await;
    let copy = json!({ "format": "TODUE", "data": export });
    assert!(again.ok("importData", copy).await["success"] == true);
    let second = again.ok("exportData", json!({})).await;
    assert!(
        without_ids_pure(&second) == without_ids_pure(&export),
        "{second:#}"
    );
    session.ok("importData", arguments).await;
    let doubled = session.ok("exportData", json!({})).await;
    let lists = doubled["laterLists"].as_array().expect("a list");
    assert!(texts_pure(lists, "listName") == ["films", "films (1)"]);
    let routines = doubled["routines"].as_array().expect("a list");
    assert!(texts_pure(routines, "name") == ["morning", "morning (1)"]);
    assert!(
        doubled["todos"]
            .as_array()
            .is_some_and(|todos| todos.len() == 4)
    );
}

pub async fn bad_records(api: Arc<Api>) {
    let session = api.user("damaged").await;
    let mut file = todue_file_pure();
    file["userTimezone"] = json!("Asia/Tokyo");
    file["todos"][0]["assignedDate"] = json!("yesterday");
    file["recurringTodos"][1]["recurrenceType"] = json!("HOURLY");
    file["laterLists"][0]["todos"][0]["text"] = json!("x".repeat(501));
    file["routines"][0]["schedules"][0]["dayOfWeek"] = json!(9);
    let arguments = json!({ "format": "TODUE", "data": file });
    let reply = session.ok("importData", arguments).await;
    assert!(reply["success"] == true && reply["message"] == IMPORTED);
    let stats = &reply["stats"];
    assert!(stats["todosImported"] == 1 && stats["recurringTodosImported"] == 1);
    assert!(stats["laterListTodosImported"] == 1 && stats["routinesImported"] == 1);
    assert!(stats["skipRecurringImported"] == 0);
    let warnings = stats["warnings"].as_array().expect("a list");
    assert!(warnings.len() == 5, "{warnings:?}");
    let expected = "Failed to import todo: plain - assignedDate is not a valid date";
    assert!(warnings.contains(&json!(expected)), "{warnings:?}");
    assert!(session.ok("me", json!({})).await["timezone"] == "UTC");
    for (format, data, message) in [
        (
            "TODUE",
            json!([]),
            "Failed to parse Todue data: the file is not a JSON object",
        ),
        (
            "TEUXDEUX",
            json!({ "workspaces": [] }),
            "No workspaces found in TeuxDeux export",
        ),
    ] {
        let arguments = json!({ "format": format, "data": data });
        let reply = session.ok("importData", arguments).await;
        let expected = json!({ "success": false, "message": message, "stats": null });
        assert!(reply == expected, "{reply}");
    }
}

fn teuxdeux_file_pure() -> Value {
    json!({ "workspaces": [{
        "recurring_todos": [
            {
                "id": "a", "text": "gym", "start_date": "2024-01-01T00:00:00Z",
                "recurrence_rule": "RRULE:FREQ=WEEKLY;INTERVAL=2",
            },
            {
                "id": "b", "text": "odd", "start_date": "2024-01-01",
                "recurrence_rule": "FREQ=HOURLY",
            },
        ],
        "calendar_todos": [
            { "text": "second", "current_date": "2024-01-15", "position": 5, "done": true },
            {
                "text": "first", "details": "bring towel", "current_date": "2024-01-15",
                "position": 2, "done": false, "recurring_todo_id": "a",
            },
            { "text": "undated", "current_date": "someday", "position": 1 },
        ],
        "list_sets": [{ "name": "Home", "lists": [{
            "name": "Garden",
            "todos": [{ "text": "dig", "position": 2 }, { "text": "plan", "position": 1 }],
        }] }],
    }] })
}

pub async fn teuxdeux(api: Arc<Api>) {
    let session = api.user("teuxdeux").await;
    let arguments = json!({ "format": "TEUXDEUX", "data": teuxdeux_file_pure() });
    let reply = session.ok("importData", arguments).await;
    assert!(reply["success"] == true, "{reply}");
    let warning = "Skipped recurring todo with unsupported recurrence rule: FREQ=HOURLY";
    assert!(reply["stats"]["warnings"] == json!([warning]), "{reply}");
    assert!(reply["stats"]["todosImported"] == 3);
    let export = session.ok("exportData", json!({})).await;
    assert!(export["recurringTodos"][0]["recurrenceType"] == "BIWEEKLY");
    let on_day = session.ok("todos", json!({ "date": "2024-01-15" })).await;
    let on_day = on_day.as_array().expect("a list");
    assert!(
        texts_pure(on_day, "text") == ["first [bring towel]", "second"],
        "{on_day:?}"
    );
    assert!(on_day[0]["recurringTodoId"].is_i64() && on_day[1]["isCompleted"] == true);
    let today = session.todos(0).await;
    assert!(
        today.iter().any(|todo| todo["text"] == "undated"),
        "{today:?}"
    );
    let lists = session.ok("laterLists", json!({})).await;
    assert!(lists[0]["listName"] == "Home: Garden");
    let items = session
        .ok("laterListTodos", json!({ "listId": lists[0]["id"] }))
        .await;
    assert!(texts_pure(items.as_array().expect("a list"), "text") == ["plan", "dig"]);
}

pub async fn import_bounds(api: Arc<Api>) {
    let session = api.user("bounds").await;
    let import = |data: Value| json!({ "format": "TODUE", "data": data });
    let large = json!({ "note": "x".repeat(10_000_001) });
    session
        .fails("importData", import(large), "Import must be at most 10 MB")
        .await;
    let many = json!({ "todos": vec![json!({}); 100_001] });
    let message = "Import must be at most 100000 records";
    session.fails("importData", import(many), message).await;
    let below = json!({ "note": "x".repeat(9_990_000) });
    assert!(session.ok("importData", import(below)).await["success"] == true);
    let oversized = import(json!({ "note": "x".repeat(12_100_000) }));
    let problem = session.call("importData", oversized).await;
    let problem = problem.expect_err("the router refuses it");
    let is_closed = problem.code == "TRANSPORT";
    assert!(
        is_closed || problem.code.starts_with("PAYLOAD_TOO_LARGE"),
        "{problem:?}"
    );
}
