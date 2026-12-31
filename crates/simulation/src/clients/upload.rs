use chrono::{DateTime, Days, NaiveDate, NaiveTime, SecondsFormat, TimeDelta, Utc};
use identity::import::Format;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use todos::model::{RecurrenceType, recurrence_name_pure};

use crate::engine::random::Random;
use crate::models::kit::{Id, When};
use crate::models::lists::{Line, ListsState, Sheet};
use crate::models::routines::{Plan, RoutinesState, Stage};
use crate::models::todos::{Entry, Series, TodosState};
use crate::models::user::{ImportParts, Upload};

const RECURRENCES: [RecurrenceType; 5] = [
    RecurrenceType::Daily,
    RecurrenceType::Weekly,
    RecurrenceType::Biweekly,
    RecurrenceType::Monthly,
    RecurrenceType::Yearly,
];

fn random_instant(date: NaiveDate, random: &mut Random) -> DateTime<Utc> {
    date.and_time(NaiveTime::MIN).and_utc() + TimeDelta::seconds(random.between(0, 80_000))
}

fn instant_text_pure(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn random_day(random: &mut Random, today: NaiveDate) -> NaiveDate {
    today - Days::new(2) + Days::new(random.below(5))
}

fn random_shuffle<Item>(random: &mut Random, items: &mut [Item]) {
    for index in (1..items.len()).rev() {
        items.swap(index, random.index(index + 1));
    }
}

fn random_recurring(random: &mut Random, today: NaiveDate, parts: &mut ImportParts) -> Vec<Value> {
    let count = random.below(3);
    (0..count)
        .map(|index| {
            let start = random_day(random, today);
            let end = random
                .chance(20)
                .then(|| start + Days::new(random.below(30)));
            let recurrence = *random.pick(&RECURRENCES);
            let text = format!("imported series {}", random.below(100));
            let record = json!({
                "id": random.below(1000),
                "exportRef": index + 7,
                "text": text,
                "recurrenceType": recurrence_name_pure(recurrence),
                "startDate": start.to_string(),
                "endDate": end.map(|date| date.to_string()),
            });
            parts.todos.series.push(Series {
                id: Id::New,
                text,
                recurrence,
                start,
                end,
            });
            record
        })
        .collect()
}

fn random_skips(random: &mut Random, today: NaiveDate, parts: &mut ImportParts) -> Vec<Value> {
    let mut records = Vec::new();
    for index in 0..parts.todos.series.len() {
        let date = random_day(random, today);
        if random.chance(40) {
            parts.todos.skips.insert((index, date));
            records.push(json!({"recurringTodoRef": index + 7, "skipDate": date.to_string()}));
        }
    }
    if random.chance(10) {
        parts.warnings += 1;
        records.push(json!({"recurringTodoRef": 99, "skipDate": today.to_string()}));
    }
    records
}

fn random_todos(random: &mut Random, today: NaiveDate, parts: &mut ImportParts) -> Vec<Value> {
    let mut records = Vec::new();
    let mut instances = BTreeSet::new();
    let mut days = BTreeMap::<NaiveDate, Vec<Entry>>::new();
    for position in 1..=random.below(7) {
        let date = random_day(random, today);
        let instance = if random.chance(80) {
            date
        } else {
            random_day(random, today)
        };
        let series = (!parts.todos.series.is_empty() && random.chance(40))
            .then(|| random.index(parts.todos.series.len()))
            .filter(|index| instances.insert((*index, instance)));
        let is_done = random.chance(30);
        let done_at = (is_done && random.chance(90)).then(|| random_instant(date, random));
        let is_rolled = random.chance(20);
        let text = format!("imported {}", random.below(1000));
        records.push(json!({
            "id": random.below(1000),
            "text": text,
            "assignedDate": date.to_string(),
            "instanceDate": instance.to_string(),
            "position": position,
            "recurringTodoRef": series.map(|index| index + 7),
            "isCompleted": is_done,
            "completedAt": done_at.map(instant_text_pure),
            "isRolledOver": is_rolled,
        }));
        days.entry(date).or_default().push(Entry {
            id: Id::New,
            text,
            instance,
            series,
            is_done,
            done_at: done_at.map(When::Known),
            is_rolled,
        });
    }
    parts.todos.days = days;
    if random.chance(20) {
        parts.warnings += 1;
        records.push(json!({"text": "undated", "assignedDate": "soon"}));
    }
    random_shuffle(random, &mut records);
    records
}

fn random_lines(random: &mut Random, today: NaiveDate) -> (Vec<Line>, Vec<Value>) {
    let mut lines = Vec::new();
    let mut records = Vec::new();
    for position in 1..=random.below(4) {
        let is_done = random.chance(30);
        let done_at = is_done.then(|| random_instant(today, random));
        let text = format!("imported item {}", random.below(100));
        records.push(json!({
            "text": text,
            "isCompleted": is_done,
            "completedAt": done_at.map(instant_text_pure),
            "position": position,
        }));
        lines.push(Line {
            id: Id::New,
            text,
            is_done,
            done_at: done_at.map(When::Known),
        });
    }
    random_shuffle(random, &mut records);
    (lines, records)
}

fn random_lists(random: &mut Random, today: NaiveDate, parts: &mut ImportParts) -> Vec<Value> {
    let mut records = Vec::new();
    for _ in 0..random.below(3) {
        let name = (*random.pick(&["Groceries", "Books", "Imported"])).to_owned();
        let (lines, todos) = random_lines(random, today);
        records.push(json!({"id": 5, "listName": name, "todos": todos}));
        parts.lists.sheets.push(Sheet {
            id: Id::New,
            name,
            lines,
        });
    }
    if random.chance(15) {
        parts.warnings += 1;
        records.push(json!({"listName": "z".repeat(101), "todos": []}));
    }
    records
}

fn random_routine(random: &mut Random) -> (Plan, Value) {
    let name = (*random.pick(&["Groceries", "Morning", "Imported"])).to_owned();
    let mut stages = Vec::new();
    let mut steps = Vec::new();
    for position in 1..=random.below(4) {
        let text = format!("imported step {}", random.below(100));
        let notes = random.chance(50).then(|| "a note".to_owned());
        steps.push(json!({"text": text, "notes": notes, "position": position}));
        stages.push(Stage {
            id: Id::New,
            text,
            notes,
        });
    }
    random_shuffle(random, &mut steps);
    let mut schedule = BTreeMap::new();
    let mut schedules = Vec::new();
    for day in 0..7 {
        if random.chance(40) {
            let time = NaiveTime::from_hms_opt(7, 15, 0).filter(|_| random.chance(70));
            let text = time.map(|_| *random.pick(&["07:15", "07:15:00"]));
            schedules.push(json!({"dayOfWeek": day, "promptTime": text}));
            schedule.insert(day, time);
        }
    }
    let record = json!({"name": name, "steps": steps, "schedules": schedules});
    let runs = Vec::new();
    let plan = Plan {
        id: Id::New,
        name,
        stages,
        schedule,
        runs,
        dismissed: BTreeSet::new(),
    };
    (plan, record)
}

fn random_todue(random: &mut Random, today: NaiveDate) -> Upload {
    let mut parts = ImportParts::default();
    let recurring = random_recurring(random, today, &mut parts);
    let skips = random_skips(random, today, &mut parts);
    let todos = random_todos(random, today, &mut parts);
    let lists = random_lists(random, today, &mut parts);
    let mut routines = Vec::new();
    for _ in 0..random.below(3) {
        let (plan, record) = random_routine(random);
        parts.routines.plans.push(plan);
        routines.push(record);
    }
    let data = json!({
        "version": "1.0",
        "userTimezone": "Asia/Tokyo",
        "recurringTodos": recurring,
        "skipRecurring": skips,
        "todos": todos,
        "laterLists": lists,
        "routines": routines,
    });
    Upload {
        format: Format::Todue,
        data,
        parts,
        is_readable: true,
    }
}

fn random_calendar(random: &mut Random, today: NaiveDate, todos: &mut TodosState) -> Vec<Value> {
    let mut records = Vec::new();
    for position in 0..random.below(5) {
        let date = random_day(random, today);
        let is_done = random.chance(40);
        records.push(json!({
            "text": "moved",
            "details": " from paper ",
            "current_date": format!("{date}T00:00:00Z"),
            "position": position,
            "done": is_done,
        }));
        todos.days.entry(date).or_default().push(Entry {
            id: Id::New,
            text: "moved [from paper]".to_owned(),
            instance: date,
            series: None,
            is_done,
            done_at: is_done.then_some(When::Now),
            is_rolled: false,
        });
    }
    records
}

fn random_teuxdeux(random: &mut Random, today: NaiveDate) -> Upload {
    let mut todos = TodosState::default();
    let start = random_day(random, today);
    let rules = [
        ("FREQ=DAILY", RecurrenceType::Daily),
        ("FREQ=WEEKLY;INTERVAL=2", RecurrenceType::Biweekly),
        ("FREQ=MONTHLY", RecurrenceType::Monthly),
    ];
    let (rule, recurrence) = *random.pick(&rules);
    let text = "swim".to_owned();
    todos.series.push(Series {
        id: Id::New,
        text,
        recurrence,
        start,
        end: None,
    });
    let mut records = random_calendar(random, today, &mut todos);
    random_shuffle(random, &mut records);
    let name = "Someday: Films".to_owned();
    let line = Line {
        id: Id::New,
        text: "Alien".to_owned(),
        is_done: false,
        done_at: None,
    };
    let lists = ListsState {
        version: 0,
        sheets: vec![Sheet {
            id: Id::New,
            name,
            lines: vec![line],
        }],
    };
    let data = json!({"workspaces": [{
        "recurring_todos": [
            {"id": 3, "text": "swim", "recurrence_rule": rule, "start_date": start.to_string()},
            {"id": 4, "text": "vote", "recurrence_rule": "FREQ=HOURLY"},
        ],
        "calendar_todos": records,
        "list_sets": [
            {"name": "Someday", "lists": [{"name": "Films", "todos": [{"text": "Alien"}]}]},
        ],
    }]});
    let parts = ImportParts {
        todos,
        lists,
        routines: RoutinesState::default(),
        warnings: 1,
    };
    Upload {
        format: Format::Teuxdeux,
        data,
        parts,
        is_readable: true,
    }
}

pub fn random_upload(random: &mut Random, today: NaiveDate) -> Upload {
    match random.below(10) {
        0 => Upload {
            format: *random.pick(&[Format::Todue, Format::Teuxdeux]),
            data: json!([1, 2]),
            parts: ImportParts::default(),
            is_readable: false,
        },
        1..=3 => random_teuxdeux(random, today),
        _ => random_todue(random, today),
    }
}
