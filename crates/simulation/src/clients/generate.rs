use chrono::{Days, NaiveDate};

use crate::clients::generate_routines::routines_operation_pure;
use crate::clients::upload::upload_pure;
use crate::cluster::adapters::Mail;
use crate::engine::random::Random;
use crate::models::account::AccountOperation;
use crate::models::kit::Id;
use crate::models::lists::ListsOperation;
use crate::models::todos::{Occurrence, Target, TodosOperation};
use crate::models::user::{Operation, UserState};

pub const MISSING_ID: i32 = 2_000_000_000;

pub const ZONES: [&str; 9] = [
    "UTC",
    "America/New_York",
    "Pacific/Kiritimati",
    "Pacific/Pago_Pago",
    "Australia/Lord_Howe",
    "Asia/Kathmandu",
    "Europe/London",
    "America/Santiago",
    "Africa/Casablanca",
];

const PASSWORDS: [&str; 7] = [
    "Passw0rd!",
    "An0ther_one",
    "short",
    "nouppercase1!",
    "NoDigits!",
    "NoSpecial1",
    " ",
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Foreign {
    pub todo: i32,
    pub series: i32,
    pub list: i32,
    pub item: i32,
    pub routine: i32,
    pub step: i32,
    pub run: i32,
}

pub struct Scene<'scene> {
    pub state: &'scene UserState,
    pub foreign: Foreign,
    pub today: NaiveDate,
    pub email: &'scene str,
    pub mails: &'scene [Mail],
}

pub const fn number_pure(id: Id) -> i32 {
    match id {
        Id::Known(id) => id,
        Id::New => MISSING_ID,
    }
}

pub fn text_pure(random: &mut Random) -> String {
    let count = random.below(1000);
    match random.below(24) {
        0 => String::new(),
        1 => " \t ".to_owned(),
        2 => "x".repeat(500),
        3 => "é".repeat(501),
        4 => "every day".to_owned(),
        5 => " every month".to_owned(),
        6 => format!("milk {count} every other  week"),
        7 => format!("rent {count} EVERY month  "),
        8 => format!("walk {count} every day"),
        9 => format!("bins {count} every week"),
        10 => format!("cake {count} Every Year"),
        11 => format!("not every daylight {count}"),
        12 => format!("glued{count}every day"),
        13 => format!("  spaced ünïcode 🎉 {count} "),
        _ => format!("task {count}"),
    }
}

pub fn target_pure(random: &mut Random, own: &[i32], foreign: i32) -> Target {
    let choice = random.below(100);
    if choice < 4 {
        return Target {
            id: foreign,
            is_foreign: true,
        };
    }
    if choice < 7 || own.is_empty() {
        return Target {
            id: MISSING_ID,
            is_foreign: false,
        };
    }
    Target {
        id: *random.pick(own),
        is_foreign: false,
    }
}

pub fn position_pure(random: &mut Random, count: usize) -> i32 {
    let count = i64::try_from(count).expect("collections are small");
    i32::try_from(random.between(-1, count + 1)).expect("positions are small")
}

pub fn date_near_pure(random: &mut Random, today: NaiveDate) -> NaiveDate {
    let offset = match random.below(10) {
        0..=3 => 0,
        4..=5 => random.between(-3, -1),
        6..=8 => random.between(1, 4),
        _ => random.between(-40, 400),
    };
    today + chrono::TimeDelta::days(offset)
}

fn occurrence_pure(random: &mut Random, scene: &Scene<'_>) -> Occurrence {
    let series: Vec<i32> = scene
        .state
        .todos
        .series
        .iter()
        .map(|item| number_pure(item.id))
        .collect();
    let soon = 0..u64::from(4 + u32::from(random.chance(20)) * 30);
    let due: Vec<Occurrence> = soon
        .flat_map(|offset| {
            let date = scene.today + Days::new(offset);
            let shown = scene
                .state
                .todos
                .read_pure(date, date, scene.today)
                .into_iter();
            shown.filter_map(|shown| {
                let id = series[shown.entry.series?];
                let target = Target {
                    id,
                    is_foreign: false,
                };
                Some(Occurrence {
                    series: target,
                    date: shown.entry.instance,
                })
            })
        })
        .collect();
    if !due.is_empty() && random.chance(85) {
        return *random.pick(&due);
    }
    let target = target_pure(random, &series, scene.foreign.series);
    Occurrence {
        series: target,
        date: date_near_pure(random, scene.today),
    }
}

pub fn todos_operation_pure(random: &mut Random, scene: &Scene<'_>) -> TodosOperation {
    let days = &scene.state.todos.days;
    let nearby = days.range(scene.today - Days::new(2)..=scene.today + Days::new(3));
    let own: Vec<i32> = nearby
        .flat_map(|(_, day)| day.iter().map(|item| number_pure(item.id)))
        .collect();
    let target = target_pure(random, &own, scene.foreign.todo);
    let shown = scene
        .state
        .todos
        .read_pure(scene.today, scene.today, scene.today)
        .len();
    let position = position_pure(random, shown);
    match random.below(20) {
        0..=4 => {
            let date = date_near_pure(random, scene.today);
            let position = random.chance(40).then_some(position);
            TodosOperation::Create(text_pure(random), date, position)
        }
        5..=6 => TodosOperation::EditText(target, text_pure(random)),
        7..=8 => TodosOperation::Move(target, position),
        9 => TodosOperation::Reschedule(target, date_near_pure(random, scene.today)),
        10..=11 => TodosOperation::Complete(target),
        12 => TodosOperation::Uncomplete(target),
        13..=14 => TodosOperation::Delete(target, random.chance(30)),
        15 => TodosOperation::CompleteInstance(occurrence_pure(random, scene)),
        16 => TodosOperation::EditInstance(occurrence_pure(random, scene), text_pure(random)),
        17 => TodosOperation::MoveInstance(occurrence_pure(random, scene), position),
        18 => {
            let occurrence = occurrence_pure(random, scene);
            TodosOperation::RescheduleInstance(occurrence, date_near_pure(random, scene.today))
        }
        _ => TodosOperation::DeleteInstance(occurrence_pure(random, scene), random.chance(30)),
    }
}

pub fn name_pure(random: &mut Random, limit: usize) -> String {
    match random.below(12) {
        0 => String::new(),
        1 => "n".repeat(limit + 1),
        2 => "n".repeat(limit),
        3 => "groceries".to_owned(),
        _ => (*random.pick(&["Groceries", "Books", "books", "Trip", "Gifts"])).to_owned(),
    }
}

fn lists_operation_pure(random: &mut Random, scene: &Scene<'_>) -> ListsOperation {
    let sheets = &scene.state.lists.sheets;
    let own: Vec<i32> = sheets.iter().map(|sheet| number_pure(sheet.id)).collect();
    let target = target_pure(random, &own, scene.foreign.list);
    let sheet = sheets.iter().find(|sheet| sheet.id == Id::Known(target.id));
    let lines: Vec<i32> = if random.chance(90) {
        sheet.map(|sheet| {
            sheet
                .lines
                .iter()
                .map(|line| number_pure(line.id))
                .collect()
        })
    } else {
        Some(
            sheets
                .iter()
                .flat_map(|sheet| &sheet.lines)
                .map(|line| number_pure(line.id))
                .collect(),
        )
    }
    .unwrap_or_default();
    let item = target_pure(random, &lines, scene.foreign.item).id;
    let position = position_pure(random, lines.len());
    if own.len() < 2 && random.chance(50) {
        return ListsOperation::CreateList(name_pure(random, 100));
    }
    match random.below(20) {
        0 => ListsOperation::ReadLists,
        1 => ListsOperation::ReadItems(target),
        2..=4 => ListsOperation::CreateList(name_pure(random, 100)),
        5 => ListsOperation::RenameList(target, name_pure(random, 100)),
        6 if random.chance(40) => ListsOperation::DeleteList(target),
        6..=11 => {
            let position = random.chance(40).then_some(position);
            ListsOperation::CreateItem(target, text_pure(random), position)
        }
        12 => ListsOperation::EditItem(target, item, text_pure(random)),
        13..=14 => ListsOperation::MoveItem(target, item, position),
        15..=16 => ListsOperation::CompleteItem(target, item, true),
        17 => ListsOperation::CompleteItem(target, item, false),
        _ => ListsOperation::DeleteItem(target, item),
    }
}

pub fn account_operation_pure(random: &mut Random, scene: &Scene<'_>) -> AccountOperation {
    let password = (*random.pick(&PASSWORDS[..])).to_owned();
    let good = PASSWORDS[random.index(2)].to_owned();
    let email = match random.below(100) {
        0..=2 => String::new(),
        3..=5 => "not an email".to_owned(),
        6..=35 => scene.email.to_uppercase(),
        _ => scene.email.to_owned(),
    };
    let mut tokens: Vec<String> = scene.mails.iter().map(|mail| mail.token.clone()).collect();
    tokens.extend([String::new(), "unknown".to_owned()]);
    let recent = tokens.len().saturating_sub(5);
    let token = tokens[recent + random.index(tokens.len() - recent)].clone();
    let account = scene.state.account.account.as_ref();
    if let Some(newest) = scene.mails.last()
        && random.chance(40)
    {
        let token = newest.token.clone();
        if newest.is_reset {
            return AccountOperation::ResetPassword(token, good);
        }
        if account.is_some_and(|account| !account.is_verified) {
            return AccountOperation::Verify(token);
        }
    }
    let choice = match account {
        None => random.below(4),
        Some(account) if !account.is_verified => random.below(12),
        Some(_) => random.below(24) + 6,
    };
    match choice {
        0..=2 => {
            let password = if random.chance(80) { good } else { password };
            let zone = random.chance(80).then(|| (*random.pick(&ZONES)).to_owned());
            AccountOperation::Register(email, password, zone)
        }
        3 | 6..=9 => AccountOperation::Login(email, password),
        4..=5 | 10..=12 => AccountOperation::Verify(token),
        13..=16 => AccountOperation::ResetPassword(token, password),
        17..=19 => AccountOperation::Me,
        20..=25 => {
            let zone = if random.chance(90) {
                *random.pick(&ZONES)
            } else {
                "utc"
            };
            AccountOperation::SetTimezone(zone.to_owned())
        }
        _ => {
            let color = *random.pick(&[Some("#4CAF50"), Some("4CAF50"), Some("#12345g"), None]);
            AccountOperation::SetColor(color.map(str::to_owned))
        }
    }
}

pub fn operation_pure(random: &mut Random, scene: &Scene<'_>) -> Operation {
    let is_ready = scene
        .state
        .account
        .account
        .as_ref()
        .is_some_and(|account| account.is_verified);
    if !is_ready {
        return Operation::Account(account_operation_pure(random, scene));
    }
    match random.below(100) {
        0..=7 => Operation::Account(account_operation_pure(random, scene)),
        8..=19 => {
            let start = scene.today - Days::new(random.below(3));
            Operation::ReadTodos(start, start + Days::new(random.below(6)))
        }
        20..=59 => Operation::Todos(todos_operation_pure(random, scene)),
        60..=76 => Operation::Lists(lists_operation_pure(random, scene)),
        77..=97 => Operation::Routines(routines_operation_pure(random, scene)),
        _ => Operation::Import(Box::new(upload_pure(random, scene.today))),
    }
}
