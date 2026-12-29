use chrono::{DateTime, NaiveDate, Utc};
use identity::import::Format;

use crate::models::account::{AccountOperation, AccountReply, AccountState};
use crate::models::kit::{Id, Matches, Window};
use crate::models::lists::{ListsOperation, ListsReply, ListsState};
use crate::models::routines::{RoutinesOperation, RoutinesReply, RoutinesState};
use crate::models::todos::{Change, Shown, TodosOperation, TodosState};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserState {
    pub account: AccountState,
    pub todos: TodosState,
    pub lists: ListsState,
    pub routines: RoutinesState,
}

#[derive(Clone, Debug)]
pub struct Upload {
    pub format: Format,
    pub data: serde_json::Value,
    pub parts: ImportParts,
    pub is_readable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ImportParts {
    pub todos: TodosState,
    pub lists: ListsState,
    pub routines: RoutinesState,
    pub warnings: usize,
}

#[derive(Clone, Debug)]
pub enum Operation {
    Account(AccountOperation),
    ReadTodos(NaiveDate, NaiveDate),
    Todos(TodosOperation),
    Lists(ListsOperation),
    Routines(RoutinesOperation),
    Import(Box<Upload>),
}

#[derive(Clone, Debug)]
pub enum Reply {
    Account(AccountReply),
    Todos(Vec<Shown>),
    Todo(Option<Shown>),
    Lists(ListsReply),
    Routines(RoutinesReply),
    Imported(bool, usize),
}

impl Matches for Reply {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Account(expected), Self::Account(actual)) => {
                expected.matches_pure(actual, window)
            }
            (Self::Todos(expected), Self::Todos(actual)) => {
                shown_match_pure(expected, actual, window)
            }
            (Self::Todo(None), Self::Todo(None)) => true,
            (Self::Todo(Some(expected)), Self::Todo(Some(actual))) => shown_match_pure(
                std::slice::from_ref(expected),
                std::slice::from_ref(actual),
                window,
            ),
            (Self::Lists(expected), Self::Lists(actual)) => expected.matches_pure(actual, window),
            (Self::Routines(expected), Self::Routines(actual)) => {
                expected.matches_pure(actual, window)
            }
            (Self::Imported(expected, warnings), Self::Imported(actual, other)) => {
                expected == actual && warnings == other
            }
            _ => false,
        }
    }
}

fn shown_match_pure(expected: &[Shown], actual: &[Shown], window: &Window) -> bool {
    expected.len() == actual.len()
        && expected.iter().zip(actual).all(|(item, other)| {
            if !item.is_virtual {
                return item.matches_pure(other, window);
            }
            let mut item = item.clone();
            item.entry.id = other.entry.id;
            other.entry.id == Id::Known(i32::MAX) && item.matches_pure(other, window)
        })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Notice {
    Todos(Change),
    List(Option<i32>, String),
    Routine(Option<i32>, String),
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub today: NaiveDate,
    pub now: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    RollOver,
    ImportTodos,
    ImportLists,
    ImportRoutines,
    Whole,
}

pub fn phases_pure(operation: &Operation) -> &'static [Phase] {
    match operation {
        Operation::ReadTodos(..) => &[Phase::RollOver, Phase::Whole],
        Operation::Import(_) => &[
            Phase::ImportTodos,
            Phase::ImportLists,
            Phase::ImportRoutines,
            Phase::Whole,
        ],
        _ => &[Phase::Whole],
    }
}

type Step = (Result<Reply, Vec<&'static str>>, Vec<Notice>);

const fn known_pure(id: Id) -> Option<i32> {
    match id {
        Id::Known(id) => Some(id),
        Id::New => None,
    }
}

impl UserState {
    pub fn apply_phase(&mut self, operation: &Operation, phase: Phase, moment: &Moment) {
        match (operation, phase) {
            (Operation::ReadTodos(start, end), Phase::RollOver) => {
                if (*start..=*end).contains(&moment.today) {
                    self.todos.roll_over(moment.today);
                }
            }
            (Operation::Import(upload), Phase::ImportTodos) => {
                self.import_todos(&upload.parts.todos)
            }
            (Operation::Import(upload), Phase::ImportLists) => {
                self.import_lists(&upload.parts.lists)
            }
            (Operation::Import(upload), Phase::ImportRoutines) => {
                self.import_routines(&upload.parts.routines);
            }
            _ => unreachable!("the operation has no such phase"),
        }
    }

    pub fn apply(&mut self, operation: &Operation, moment: &Moment) -> Step {
        match operation {
            Operation::Account(operation) => {
                let outcome = self.account.apply(operation, moment.now);
                (
                    outcome.map(Reply::Account).map_err(|error| vec![error]),
                    Vec::new(),
                )
            }
            Operation::ReadTodos(start, end) => {
                let todos = self.todos.read_pure(*start, *end, moment.today);
                (Ok(Reply::Todos(todos)), Vec::new())
            }
            Operation::Todos(operation) => match self.todos.apply(operation, moment.today) {
                Ok(success) => {
                    let notices = success.changes.into_iter().map(Notice::Todos).collect();
                    (Ok(Reply::Todo(success.shown)), notices)
                }
                Err(error) => (Err(vec![error]), Vec::new()),
            },
            Operation::Lists(operation) => match self.lists.apply(operation) {
                Ok(success) => {
                    let notice = success
                        .change
                        .map(|(id, action)| Notice::List(known_pure(id), format!("{action:?}")));
                    (
                        Ok(Reply::Lists(success.reply)),
                        notice.into_iter().collect(),
                    )
                }
                Err(errors) => (Err(errors), Vec::new()),
            },
            Operation::Routines(operation) => match self.routines.apply(operation, moment.today) {
                Ok(success) => {
                    let notice = success
                        .change
                        .map(|(id, action)| Notice::Routine(known_pure(id), format!("{action:?}")));
                    (
                        Ok(Reply::Routines(success.reply)),
                        notice.into_iter().collect(),
                    )
                }
                Err(errors) => (Err(errors), Vec::new()),
            },
            Operation::Import(upload) => (
                Ok(Reply::Imported(upload.is_readable, upload.parts.warnings)),
                Vec::new(),
            ),
        }
    }

    fn import_todos(&mut self, parts: &TodosState) {
        let offset = self.todos.series.len();
        self.todos.series.extend(parts.series.iter().cloned());
        let skips = parts
            .skips
            .iter()
            .map(|(index, date)| (index + offset, *date));
        self.todos.skips.extend(skips);
        for (date, entries) in &parts.days {
            let mut day = self.todos.days.remove(date).unwrap_or_default();
            for entry in entries {
                let mut entry = entry.clone();
                entry.series = entry.series.map(|index| index + offset);
                day.push(entry);
            }
            day.sort_by_key(|entry| entry.is_done);
            self.todos.days.insert(*date, day);
        }
    }

    fn import_lists(&mut self, parts: &ListsState) {
        for sheet in &parts.sheets {
            let mut sheet = sheet.clone();
            let names = self.lists.sheets.iter().map(|sheet| sheet.name.as_str());
            sheet.name = free_name_pure(&sheet.name, &names.collect::<Vec<&str>>());
            self.lists.sheets.push(sheet);
        }
    }

    fn import_routines(&mut self, parts: &RoutinesState) {
        for plan in &parts.plans {
            let mut plan = plan.clone();
            let names = self.routines.plans.iter().map(|plan| plan.name.as_str());
            plan.name = free_name_pure(&plan.name, &names.collect::<Vec<&str>>());
            self.routines.plans.push(plan);
        }
    }
}

fn free_name_pure(name: &str, taken: &[&str]) -> String {
    let mut candidate = name.to_owned();
    for number in 1..=taken.len() {
        if !taken.contains(&candidate.as_str()) {
            break;
        }
        candidate = format!("{name} ({number})");
    }
    candidate
}

pub fn states_match_pure(expected: &UserState, actual: &UserState, window: &Window) -> bool {
    expected.account.matches_pure(&actual.account, window)
        && expected.todos.matches_pure(&actual.todos, window)
        && expected.lists.matches_pure(&actual.lists, window)
        && expected.routines.matches_pure(&actual.routines, window)
}

pub fn changed_lines_pure(expected: &str, actual: &str) -> String {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let pairs = expected.iter().zip(&actual);
    let same = pairs.take_while(|(line, other)| line == other).count();
    let part = |lines: &[&str]| {
        let end = lines.len().min(same + 25);
        lines[same.saturating_sub(15)..end].join("\n")
    };
    format!("expected\n{}\nactual\n{}\n", part(&expected), part(&actual))
}

pub fn differences_pure(expected: &UserState, actual: &UserState, window: &Window) -> String {
    let parts = [
        (
            expected.account.matches_pure(&actual.account, window),
            format!("{:#?}", expected.account),
            format!("{:#?}", actual.account),
        ),
        (
            expected.todos.matches_pure(&actual.todos, window),
            format!("{:#?}", expected.todos),
            format!("{:#?}", actual.todos),
        ),
        (
            expected.lists.matches_pure(&actual.lists, window),
            format!("{:#?}", expected.lists),
            format!("{:#?}", actual.lists),
        ),
        (
            expected.routines.matches_pure(&actual.routines, window),
            format!("{:#?}", expected.routines),
            format!("{:#?}", actual.routines),
        ),
    ];
    let wrong = parts.into_iter().filter(|(is_same, _, _)| !is_same);
    wrong
        .map(|(_, expected, actual)| changed_lines_pure(&expected, &actual))
        .collect()
}
