use futures::future::join_all;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::api::{Api, Session, texts_pure};

const DEVICE_CHANGES: u32 = 12;
const ATTEMPTS_MAX: u32 = 200;

struct Service {
    create: &'static str,
    remove: &'static str,
    read: &'static str,
    events: &'static str,
    key: &'static str,
}

const SERVICES: [Service; 3] = [
    Service {
        create: "createTodo",
        remove: "deleteTodo",
        read: "todos",
        events: "todoEvents",
        key: "text",
    },
    Service {
        create: "createLaterList",
        remove: "deleteLaterList",
        read: "laterLists",
        events: "laterListEvents",
        key: "listName",
    },
    Service {
        create: "createRoutine",
        remove: "deleteRoutine",
        read: "routines",
        events: "routineEvents",
        key: "name",
    },
];

fn creation_pure(session: &Session, service: &Service, text: &str) -> Value {
    let mut arguments = json!({ service.key: text });
    if service.create == "createTodo" {
        arguments["assignedDate"] = json!(session.day_pure(1));
    }
    arguments
}

async fn create(session: &Session, service: &Service, text: &str, version: i64) -> Option<Value> {
    let mut arguments = creation_pure(session, service, text);
    arguments["version"] = json!(version);
    match session.raw(service.create, arguments.clone()).await {
        Ok(created) => Some(created),
        Err(problem) => {
            assert!(problem.code == "CONFLICT", "{problem:?}");
            None
        }
    }
}

async fn read(session: &Session, service: &Service) -> (i64, Vec<String>) {
    let arguments = if service.read == "todos" {
        json!({ "date": session.day_pure(1) })
    } else {
        json!({})
    };
    let read = session.raw(service.read, arguments).await;
    let read = read.expect("it is read");
    let version = read["version"].as_i64().expect("a version");
    let rows = read["data"].as_array().expect("a list");
    (version, texts_pure(rows, service.key))
}

pub async fn wrong_versions(api: Arc<Api>) {
    for service in &SERVICES {
        let session = api.user("wrongversions").await;
        assert!(read(&session, service).await == (0, Vec::new()));
        for (text, version) in [("one", 1), ("two", 2)] {
            assert!(create(&session, service, text, version).await.is_some());
        }
        for version in [1, 2, 4, 0, -1, i64::from(i32::MAX), i64::from(i32::MIN)] {
            let mut arguments = creation_pure(&session, service, "wrong");
            arguments["version"] = json!(version);
            session.conflicts(service.create, arguments).await;
        }
        let expected = ["one", "two"].map(str::to_owned).to_vec();
        assert!(read(&session, service).await == (2, expected));
    }
}

pub async fn refused_edits_keep_the_version(api: Arc<Api>) {
    let session = api.user("keptversions").await;
    for service in &SERVICES {
        let mut events = session.listen(service.events).await;
        let (version, _) = read(&session, service).await;
        let mut blank = creation_pure(&session, service, " ");
        blank["version"] = json!(version + 9);
        let problem = session.raw(service.create, blank).await;
        let problem = problem.expect_err("the text is blank");
        assert!(problem.code == "BAD_REQUEST", "{problem:?}");
        let missing = json!({ "id": 2_000_000_000, "version": version + 1 });
        let problem = session.raw(service.remove, missing).await;
        let problem = problem.expect_err("nothing has this id");
        assert!(problem.code == "BAD_REQUEST", "{problem:?}");
        assert!(read(&session, service).await == (version, Vec::new()));
        events.stays_quiet().await;
        assert!(
            create(&session, service, "good", version + 1)
                .await
                .is_some()
        );
        let event = events.next(std::time::Duration::from_secs(15)).await;
        assert!(event.is_some_and(|event| event["version"] == version + 1));
    }
}

pub async fn simultaneous_edits(api: Arc<Api>) {
    let session = api.user("sameversion").await;
    for service in &SERVICES {
        let texts: Vec<String> = (0..8).map(|index| format!("edit {index}")).collect();
        let calls = texts.iter().map(|text| create(&session, service, text, 1));
        let replies = join_all(calls).await;
        let accepted: Vec<&Value> = replies.iter().flatten().collect();
        assert!(accepted.len() == 1, "{replies:?}");
        let kept = vec![
            accepted[0][service.key]
                .as_str()
                .expect("a text")
                .to_owned(),
        ];
        assert!(read(&session, service).await == (1, kept));
    }
}

async fn device(session: Session, service: &Service, name: &str) {
    for index in 0..DEVICE_CHANGES {
        let text = format!("{name} {index:02}");
        let mut is_saved = false;
        for _ in 0..ATTEMPTS_MAX {
            let arguments = creation_pure(&session, service, &text);
            is_saved = match session.call(service.create, arguments).await {
                Ok(_) => true,
                Err(problem) => {
                    assert!(problem.code == "CONFLICT", "{problem:?}");
                    false
                }
            };
            if is_saved {
                break;
            }
        }
        assert!(is_saved, "{text} was refused every time");
    }
}

pub async fn two_devices(api: Arc<Api>) {
    let session = api.user("twodevices").await;
    for service in &SERVICES {
        let phone = device(session.on_another_device(), service, "phone");
        let laptop = device(session.on_another_device(), service, "laptop");
        tokio::join!(phone, laptop);
        let (version, mut texts) = read(&session, service).await;
        texts.sort();
        let names = ["laptop", "phone"].into_iter();
        let expected: Vec<String> = names
            .flat_map(|name| (0..DEVICE_CHANGES).map(move |index| format!("{name} {index:02}")))
            .collect();
        assert!(version == i64::from(DEVICE_CHANGES) * 2);
        assert!(texts == expected, "{texts:?}");
    }
}

pub async fn import_with_a_device_open(api: Arc<Api>) {
    let session = api.user("importopen").await;
    let (mut events, mut before) = (Vec::new(), Vec::new());
    for service in &SERVICES {
        events.push(session.listen(service.events).await);
        before.push(read(&session, service).await.0);
    }
    let date = session.day_pure(1);
    let data = json!({
        "todos": [{ "text": "imported", "assignedDate": date, "instanceDate": date }],
        "laterLists": [{ "listName": "imported", "todos": [] }],
        "routines": [{ "name": "imported" }],
    });
    let arguments = json!({ "format": "TODUE", "data": data });
    session.ok("importData", arguments).await;
    let list = json!({ "listId": null, "action": "LIST_CREATED" });
    let routine = json!({ "routineId": null, "action": "ROUTINE_CREATED" });
    let expected = [
        ("RECURRING_CHANGED", json!({ "dates": [] })),
        ("LATER_LIST_CHANGED", list),
        ("ROUTINE_CHANGED", routine),
    ];
    for (events, expected) in events.iter_mut().zip(&expected) {
        events.expect(std::slice::from_ref(expected)).await;
        events.stays_quiet().await;
    }
    for (service, before) in SERVICES.iter().zip(before) {
        assert!(
            create(&session, service, "too late", before + 1)
                .await
                .is_none()
        );
        let (version, texts) = read(&session, service).await;
        assert!(version == before + 1 && texts == ["imported"]);
        assert!(
            create(&session, service, "in time", version + 1)
                .await
                .is_some()
        );
    }
}
