use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, texts_pure};

fn change_pure(list: &Value, action: &str) -> (&'static str, Value) {
    (
        "LATER_LIST_CHANGED",
        json!({ "listId": list["id"], "action": action }),
    )
}

pub async fn lists(api: Arc<Api>) {
    let session = api.user("lists").await;
    let mut events = session.listen("laterListEvents").await;
    let list = session
        .ok("createLaterList", json!({ "listName": "books" }))
        .await;
    assert!(list == json!({ "id": list["id"], "listName": "books" }));
    events.expect(&[change_pure(&list, "LIST_CREATED")]).await;
    session
        .ok("createLaterList", json!({ "listName": "Apples" }))
        .await;
    let renamed = json!({ "id": list["id"], "listName": "Books" });
    session.ok("updateLaterListName", renamed).await;
    let all = session.ok("laterLists", json!({})).await;
    assert!(texts_pure(all.as_array().expect("a list"), "listName") == ["Apples", "Books"]);
    events
        .expect(&[
            change_pure(&all[0], "LIST_CREATED"),
            change_pure(&list, "LIST_UPDATED"),
        ])
        .await;
    items(&session, &list, &mut events).await;
    let removed = session
        .ok("deleteLaterList", json!({ "id": list["id"] }))
        .await;
    assert!(removed == json!({ "message": "List deleted successfully" }));
    events.expect(&[change_pure(&list, "LIST_DELETED")]).await;
    let gone = json!({ "listId": list["id"] });
    session
        .fails("laterListTodos", gone, "List not found")
        .await;
}

async fn items(
    session: &crate::api::Session,
    list: &Value,
    events: &mut crate::listener::Listener,
) {
    let updated = change_pure(list, "TODOS_UPDATED");
    let create = |text: &str, position: Option<i32>| {
        json!({
            "listId": list["id"], "text": text, "position": position,
        })
    };
    let dune = session
        .ok("createLaterListTodo", create("Dune", None))
        .await;
    let expected = json!({
        "id": dune["id"], "text": "Dune", "isCompleted": false, "completedAt": null,
        "position": 1,
    });
    assert!(dune == expected, "{dune}");
    session
        .ok("createLaterListTodo", create("Emma", Some(1)))
        .await;
    session
        .ok("createLaterListTodo", create("Ulysses", None))
        .await;
    let of = |extra: Value| {
        let mut arguments = json!({ "listId": list["id"], "id": dune["id"] });
        let fields = arguments.as_object_mut().expect("an object");
        fields.extend(extra.as_object().expect("an object").clone());
        arguments
    };
    session
        .ok("updateLaterListTodoText", of(json!({ "text": "Dune 2" })))
        .await;
    let moved = session
        .ok("updateLaterListTodoPosition", of(json!({ "position": 2 })))
        .await;
    assert!(moved["position"] == 3);
    let done = session.ok("completeLaterListTodo", of(json!({}))).await;
    assert!(done["isCompleted"] == true && done["completedAt"].is_string());
    let undone = session.ok("uncompleteLaterListTodo", of(json!({}))).await;
    assert!(undone["position"] == 3 && undone["completedAt"].is_null());
    let items = session
        .ok("laterListTodos", json!({ "listId": list["id"] }))
        .await;
    let items = items.as_array().expect("a list");
    assert!(texts_pure(items, "text") == ["Emma", "Ulysses", "Dune 2"]);
    let removed = session.ok("deleteLaterListTodo", of(json!({}))).await;
    assert!(removed == json!({ "message": "Todo deleted successfully" }));
    let eight: Vec<(&str, Value)> = (0..8).map(|_| updated.clone()).collect();
    events.expect(&eight).await;
    events.stays_quiet().await;
}

pub async fn simultaneous_names(api: Arc<Api>) {
    let session = api.user("names").await;
    let calls = (0..8).map(|_| session.call("createLaterList", json!({ "listName": "one" })));
    let lists = futures::future::join_all(calls).await;
    assert!(
        lists.iter().filter(|reply| reply.is_ok()).count() == 1,
        "{lists:?}"
    );
    let calls = (0..8).map(|_| session.call("createRoutine", json!({ "name": "one" })));
    let routines = futures::future::join_all(calls).await;
    assert!(
        routines.iter().filter(|reply| reply.is_ok()).count() == 1,
        "{routines:?}"
    );
}

pub async fn refusals(api: Arc<Api>) {
    let session = api.user("listrefusals").await;
    let list = session
        .ok("createLaterList", json!({ "listName": "one" }))
        .await;
    let other = session
        .ok("createLaterList", json!({ "listName": "two" }))
        .await;
    let name = |name: &str| json!({ "listName": name });
    session
        .fails("createLaterList", name(""), "List name is required")
        .await;
    let long = "List name must be at most 100 characters";
    session
        .fails("createLaterList", name(&"n".repeat(101)), long)
        .await;
    let taken = "A list with this name already exists";
    session.fails("createLaterList", name("one"), taken).await;
    let rename = json!({ "id": list["id"], "listName": "two" });
    session.fails("updateLaterListName", rename, taken).await;
    let create = |text: &str| json!({ "listId": list["id"], "text": text });
    let item = session.ok("createLaterListTodo", create("item")).await;
    session
        .fails("createLaterListTodo", create(" "), "Text is required")
        .await;
    let long = "Text must be at most 500 characters";
    session
        .fails("createLaterListTodo", create(&"t".repeat(501)), long)
        .await;
    let elsewhere = json!({ "listId": other["id"], "id": item["id"] });
    let message = "Todo does not belong to this list";
    session
        .fails("completeLaterListTodo", elsewhere, message)
        .await;
    let missing = json!({ "listId": list["id"], "id": 2_000_000_000 });
    session
        .fails("completeLaterListTodo", missing, "Todo not found")
        .await;
    for (position, message) in [
        (-1, "Position must be non-negative"),
        (1, "Position is out of range"),
    ] {
        let arguments = json!({ "listId": list["id"], "id": item["id"], "position": position });
        session
            .fails("updateLaterListTodoPosition", arguments, message)
            .await;
    }
}
