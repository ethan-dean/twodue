use chrono::NaiveDate;
use std::collections::BTreeMap;

use crate::clients::generate::number_pure;
use crate::models::lists::{ListsOperation, ListsReply};
use crate::models::routines::{RoutinesOperation, RoutinesReply};
use crate::models::todos::{Target, TodosOperation};
use crate::models::user::{Operation, Reply};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Day(NaiveDate),
    Lists,
    List(i32),
    Routines,
    Routine(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub is_done: bool,
}

pub type Rows = BTreeMap<i32, Row>;

#[derive(Clone, Debug)]
pub enum Change {
    Add(Part, String),
    Edit(Part, i32, String),
    Finish(Part, i32, bool),
    Move(Part, i32, Part),
    Remove(Part, i32),
}

impl Row {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            is_done: false,
        }
    }
}

const fn own_pure(id: i32) -> Target {
    Target {
        id,
        is_foreign: false,
    }
}

impl Part {
    pub const fn read_pure(self) -> Operation {
        match self {
            Self::Day(date) => Operation::ReadTodos(date, date),
            Self::Lists => Operation::Lists(ListsOperation::ReadLists, 0),
            Self::List(id) => Operation::Lists(ListsOperation::ReadItems(own_pure(id)), 0),
            Self::Routines => Operation::Routines(RoutinesOperation::ReadAll, 0),
            Self::Routine(id) => Operation::Routines(RoutinesOperation::Read(own_pure(id)), 0),
        }
    }

    pub const fn is_day_pure(self) -> bool {
        matches!(self, Self::Day(_))
    }

    pub const fn is_finishable_pure(self) -> bool {
        matches!(self, Self::Day(_) | Self::List(_))
    }
}

impl Change {
    pub fn text_pure(&self) -> Option<&str> {
        match self {
            Self::Add(_, text) | Self::Edit(_, _, text) => Some(text),
            _ => None,
        }
    }
}

pub fn rows_pure(reply: Reply) -> (Rows, i32) {
    let named = |rows: Vec<(crate::models::kit::Id, String)>| {
        let rows = rows.into_iter();
        rows.map(|(id, name)| (number_pure(id), Row::new(&name)))
            .collect()
    };
    match reply {
        Reply::Todos(todos, version) => {
            let rows = todos.into_iter().map(|shown| {
                let entry = shown.entry;
                let row = Row {
                    text: entry.text,
                    is_done: entry.is_done,
                };
                (number_pure(entry.id), row)
            });
            (rows.collect(), version)
        }
        Reply::Lists(ListsReply::Lists(lists), Some(version)) => (named(lists), version),
        Reply::Lists(ListsReply::Items(lines), Some(version)) => {
            let rows = lines.into_iter().map(|line| {
                let row = Row {
                    text: line.text,
                    is_done: line.is_done,
                };
                (number_pure(line.id), row)
            });
            (rows.collect(), version)
        }
        Reply::Routines(RoutinesReply::Summaries(plans), Some(version)) => {
            let plans = plans.into_iter().map(|(id, name, _)| (id, name));
            (named(plans.collect()), version)
        }
        Reply::Routines(RoutinesReply::Detail(plan), Some(version)) => {
            let stages = plan.stages.into_iter().map(|stage| (stage.id, stage.text));
            (named(stages.collect()), version)
        }
        _ => panic!("a read answered with something else"),
    }
}

pub fn added_id_pure(reply: &Reply) -> Option<i32> {
    match reply {
        Reply::Todo(shown) => shown.as_ref().map(|shown| number_pure(shown.entry.id)),
        Reply::Lists(ListsReply::List(id, _), None) => Some(number_pure(*id)),
        Reply::Lists(ListsReply::Item(line, _), None) => Some(number_pure(line.id)),
        Reply::Routines(RoutinesReply::Summary(id, ..), None) => Some(number_pure(*id)),
        Reply::Routines(RoutinesReply::Step(stage, _), None) => Some(number_pure(stage.id)),
        _ => None,
    }
}

fn todos_pure(change: &Change, date: NaiveDate) -> TodosOperation {
    match change {
        Change::Add(_, text) => TodosOperation::Create(text.clone(), date, None),
        Change::Edit(_, id, text) => TodosOperation::EditText(own_pure(*id), text.clone()),
        Change::Finish(_, id, true) => TodosOperation::Complete(own_pure(*id)),
        Change::Finish(_, id, false) => TodosOperation::Uncomplete(own_pure(*id)),
        Change::Move(_, id, Part::Day(date)) => TodosOperation::Reschedule(own_pure(*id), *date),
        Change::Move(..) => unreachable!("a todo moves between days"),
        Change::Remove(_, id) => TodosOperation::Delete(own_pure(*id), false),
    }
}

fn lists_pure(change: &Change) -> ListsOperation {
    match change {
        Change::Add(_, name) => ListsOperation::CreateList(name.clone()),
        Change::Edit(_, id, name) => ListsOperation::RenameList(own_pure(*id), name.clone()),
        Change::Finish(..) | Change::Move(..) => unreachable!("lists have no such change"),
        Change::Remove(_, id) => ListsOperation::DeleteList(own_pure(*id)),
    }
}

fn items_pure(change: &Change, list: Target) -> ListsOperation {
    match change {
        Change::Add(_, text) => ListsOperation::CreateItem(list, text.clone(), None),
        Change::Edit(_, id, text) => ListsOperation::EditItem(list, *id, text.clone()),
        Change::Finish(_, id, is_done) => ListsOperation::CompleteItem(list, *id, *is_done),
        Change::Move(_, id, _) => ListsOperation::MoveItem(list, *id, 0),
        Change::Remove(_, id) => ListsOperation::DeleteItem(list, *id),
    }
}

fn routines_pure(change: &Change) -> RoutinesOperation {
    match change {
        Change::Add(_, name) => RoutinesOperation::Create(name.clone()),
        Change::Edit(_, id, name) => RoutinesOperation::Rename(own_pure(*id), name.clone()),
        Change::Finish(_, id, _) => RoutinesOperation::Dismiss(own_pure(*id)),
        Change::Move(_, id, _) => RoutinesOperation::Start(own_pure(*id)),
        Change::Remove(_, id) => RoutinesOperation::Delete(own_pure(*id)),
    }
}

fn steps_pure(change: &Change, routine: Target) -> RoutinesOperation {
    match change {
        Change::Add(_, text) => RoutinesOperation::AddStep(routine, text.clone(), None, None),
        Change::Edit(_, id, text) => RoutinesOperation::EditStep(routine, *id, text.clone()),
        Change::Finish(_, id, _) => RoutinesOperation::NoteStep(routine, *id, None),
        Change::Move(_, id, _) => RoutinesOperation::MoveStep(routine, *id, 0),
        Change::Remove(_, id) => RoutinesOperation::DeleteStep(routine, *id),
    }
}

pub fn operation_pure(change: &Change, version: i32) -> Operation {
    let (Change::Add(part, _)
    | Change::Edit(part, ..)
    | Change::Finish(part, ..)
    | Change::Move(part, ..)
    | Change::Remove(part, _)) = change;
    match part {
        Part::Day(date) => Operation::Todos(todos_pure(change, *date), version),
        Part::Lists => Operation::Lists(lists_pure(change), version),
        Part::List(id) => Operation::Lists(items_pure(change, own_pure(*id)), version),
        Part::Routines => Operation::Routines(routines_pure(change), version),
        Part::Routine(id) => Operation::Routines(steps_pure(change, own_pure(*id)), version),
    }
}
