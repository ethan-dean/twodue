use chrono::{DateTime, NaiveDate, Utc};
use identity::import::Format;
use lists::model::ListAction;
use routines::model::RoutineAction;

use crate::models::account::{AccountOperation, AccountReply, AccountState};
use crate::models::kit::{Id, Matches, Window, is_input_error_pure};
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
    Todos(TodosOperation, i32),
    Lists(ListsOperation, i32),
    Routines(RoutinesOperation, i32),
    Import(Box<Upload>),
}

#[derive(Clone, Debug)]
pub enum Reply {
    Account(AccountReply),
    Todos(Vec<Shown>, i32),
    Todo(Option<Shown>),
    Lists(ListsReply, Option<i32>),
    Routines(RoutinesReply, Option<i32>),
    Imported(bool, usize),
}

impl Matches for Reply {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Account(expected), Self::Account(actual)) => {
                expected.matches_pure(actual, window)
            }
            (Self::Todos(expected, version), Self::Todos(actual, other)) => {
                version == other && shown_match_pure(expected, actual, window)
            }
            (Self::Todo(None), Self::Todo(None)) => true,
            (Self::Todo(Some(expected)), Self::Todo(Some(actual))) => shown_match_pure(
                std::slice::from_ref(expected),
                std::slice::from_ref(actual),
                window,
            ),
            (Self::Lists(expected, version), Self::Lists(actual, other)) => {
                version == other && expected.matches_pure(actual, window)
            }
            (Self::Routines(expected, version), Self::Routines(actual, other)) => {
                version == other && expected.matches_pure(actual, window)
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Todos(i32, Change),
    List(i32, Option<Id>, ListAction),
    Routine(i32, Option<Id>, RoutineAction),
}

impl Matches for Notice {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Todos(..), Self::Todos(..)) => self == actual,
            (Self::List(version, id, action), Self::List(actual, other_id, other)) => {
                version == actual && action == other && id.matches_pure(other_id, window)
            }
            (Self::Routine(version, id, action), Self::Routine(actual, other_id, other)) => {
                version == actual && action == other && id.matches_pure(other_id, window)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Messages(Vec<&'static str>),
    Conflict,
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

type Step = (Result<Reply, Refusal>, Vec<Notice>);

fn edited<State: Clone, Success>(
    state: &mut State,
    is_current: bool,
    apply: impl FnOnce(&mut State) -> Result<Success, Vec<&'static str>>,
) -> Result<Success, Refusal> {
    if is_current {
        return apply(state).map_err(Refusal::Messages);
    }
    match apply(&mut state.clone()) {
        Err(messages) if messages.iter().all(|message| is_input_error_pure(message)) => {
            Err(Refusal::Messages(messages))
        }
        _ => Err(Refusal::Conflict),
    }
}

impl UserState {
    pub fn apply_phase(
        &mut self,
        operation: &Operation,
        phase: Phase,
        moment: &Moment,
    ) -> Option<Notice> {
        match (operation, phase) {
            (Operation::ReadTodos(start, end), Phase::RollOver) => {
                let is_shown = (*start..=*end).contains(&moment.today);
                if !is_shown || !self.todos.roll_over(moment.today) {
                    return None;
                }
                self.todos.version += 1;
                Some(Notice::Todos(self.todos.version, Change::Series))
            }
            (Operation::Import(upload), Phase::ImportTodos) => {
                self.import_todos(&upload.parts.todos)
            }
            (Operation::Import(upload), Phase::ImportLists) => {
                self.import_lists(&upload.parts.lists)
            }
            (Operation::Import(upload), Phase::ImportRoutines) => {
                self.import_routines(&upload.parts.routines)
            }
            _ => unreachable!("the operation has no such phase"),
        }
    }

    pub fn apply(&mut self, operation: &Operation, moment: &Moment) -> Step {
        let messages = |error| Refusal::Messages(vec![error]);
        match operation {
            Operation::Account(operation) => {
                let outcome = self.account.apply(operation, moment.now);
                (outcome.map(Reply::Account).map_err(messages), Vec::new())
            }
            Operation::ReadTodos(start, end) => {
                let todos = self.todos.read_pure(*start, *end, moment.today);
                (Ok(Reply::Todos(todos, self.todos.version)), Vec::new())
            }
            Operation::Todos(operation, version) => {
                self.apply_todos(operation, *version, moment.today)
            }
            Operation::Lists(operation, version) => self.apply_lists(operation, *version),
            Operation::Routines(operation, version) => {
                self.apply_routines(operation, *version, moment.today)
            }
            Operation::Import(upload) => (
                Ok(Reply::Imported(upload.is_readable, upload.parts.warnings)),
                Vec::new(),
            ),
        }
    }

    fn apply_todos(&mut self, operation: &TodosOperation, version: i32, today: NaiveDate) -> Step {
        let is_current = version == self.todos.version + 1;
        let outcome = edited(&mut self.todos, is_current, |todos| {
            todos.apply(operation, today).map_err(|error| vec![error])
        });
        match outcome {
            Err(refusal) => (Err(refusal), Vec::new()),
            Ok(success) => {
                self.todos.version = version;
                let notice = Notice::Todos(version, success.change);
                (Ok(Reply::Todo(success.shown)), vec![notice])
            }
        }
    }

    fn apply_lists(&mut self, operation: &ListsOperation, version: i32) -> Step {
        let stored = self.lists.version;
        let is_current = operation.is_read_pure() || version == stored + 1;
        let outcome = edited(&mut self.lists, is_current, |lists| lists.apply(operation));
        match outcome {
            Err(refusal) => (Err(refusal), Vec::new()),
            Ok(success) => {
                let Some((id, action)) = success.change else {
                    return (Ok(Reply::Lists(success.reply, Some(stored))), Vec::new());
                };
                self.lists.version = version;
                let notice = Notice::List(version, Some(id), action);
                (Ok(Reply::Lists(success.reply, None)), vec![notice])
            }
        }
    }

    fn apply_routines(
        &mut self,
        operation: &RoutinesOperation,
        version: i32,
        today: NaiveDate,
    ) -> Step {
        let stored = self.routines.version;
        let is_current = operation.is_read_pure() || version == stored + 1;
        let outcome = edited(&mut self.routines, is_current, |routines| {
            routines.apply(operation, today)
        });
        match outcome {
            Err(refusal) => (Err(refusal), Vec::new()),
            Ok(success) => {
                let Some((id, action)) = success.change else {
                    return (Ok(Reply::Routines(success.reply, Some(stored))), Vec::new());
                };
                self.routines.version = version;
                let notice = Notice::Routine(version, Some(id), action);
                (Ok(Reply::Routines(success.reply, None)), vec![notice])
            }
        }
    }

    fn import_todos(&mut self, parts: &TodosState) -> Option<Notice> {
        if parts.series.is_empty() && parts.days.is_empty() {
            return None;
        }
        self.todos.version += 1;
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
        Some(Notice::Todos(self.todos.version, Change::Series))
    }

    fn import_lists(&mut self, parts: &ListsState) -> Option<Notice> {
        if parts.sheets.is_empty() {
            return None;
        }
        self.lists.version += 1;
        for sheet in &parts.sheets {
            let mut sheet = sheet.clone();
            let names = self.lists.sheets.iter().map(|sheet| sheet.name.as_str());
            sheet.name = free_name_pure(&sheet.name, &names.collect::<Vec<&str>>());
            self.lists.sheets.push(sheet);
        }
        Some(Notice::List(
            self.lists.version,
            None,
            ListAction::ListCreated,
        ))
    }

    fn import_routines(&mut self, parts: &RoutinesState) -> Option<Notice> {
        if parts.plans.is_empty() {
            return None;
        }
        self.routines.version += 1;
        for plan in &parts.plans {
            let mut plan = plan.clone();
            let names = self.routines.plans.iter().map(|plan| plan.name.as_str());
            plan.name = free_name_pure(&plan.name, &names.collect::<Vec<&str>>());
            self.routines.plans.push(plan);
        }
        Some(Notice::Routine(
            self.routines.version,
            None,
            RoutineAction::RoutineCreated,
        ))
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
