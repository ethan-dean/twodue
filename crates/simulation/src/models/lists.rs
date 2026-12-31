use crate::models::kit::{
    Id, LIST_NAME_REQUIRED, LIST_NAME_TOO_LONG, POSITION_NEGATIVE, POSITION_OUT_OF_RANGE, When,
    at_pure, check_item_text_pure, check_words_pure, index_pure, matches_exactly, matches_fields,
};
use crate::models::todos::Target;
use crate::stores::lists::ListsTables;

matches_exactly!(lists::model::ListAction);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: Id,
    pub text: String,
    pub is_done: bool,
    pub done_at: Option<When>,
}

matches_fields!(Line {
    id,
    text,
    is_done,
    done_at
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    pub lines: Vec<Line>,
}

matches_fields!(Sheet { id, name, lines });

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListsState {
    pub version: i32,
    pub sheets: Vec<Sheet>,
}

matches_fields!(ListsState { version, sheets });

#[derive(Clone, Debug)]
pub enum ListsOperation {
    ReadLists,
    ReadItems(Target),
    CreateList(String),
    RenameList(Target, String),
    DeleteList(Target),
    CreateItem(Target, String, Option<i32>),
    EditItem(Target, i32, String),
    MoveItem(Target, i32, i32),
    CompleteItem(Target, i32, bool),
    DeleteItem(Target, i32),
}

#[derive(Clone, Debug)]
pub enum ListsReply {
    Lists(Vec<(Id, String)>),
    Items(Vec<Line>),
    List(Id, String),
    Item(Line, i32),
    Deleted,
}

#[derive(Clone, Debug)]
pub struct ListsSuccess {
    pub reply: ListsReply,
    pub change: Option<(Id, lists::model::ListAction)>,
}

type Outcome = Result<ListsSuccess, &'static str>;

impl crate::models::kit::Matches for ListsReply {
    fn matches_pure(&self, actual: &Self, window: &crate::models::kit::Window) -> bool {
        match (self, actual) {
            (Self::Lists(expected), Self::Lists(actual)) => {
                expected.len() == actual.len()
                    && expected.iter().zip(actual).all(|(item, other)| {
                        item.0.matches_pure(&other.0, window) && item.1 == other.1
                    })
            }
            (Self::Items(expected), Self::Items(actual)) => expected.matches_pure(actual, window),
            (Self::List(id, name), Self::List(actual, other)) => {
                id.matches_pure(actual, window) && name == other
            }
            (Self::Item(line, position), Self::Item(actual, other)) => {
                line.matches_pure(actual, window) && position == other
            }
            (Self::Deleted, Self::Deleted) => true,
            _ => false,
        }
    }
}

const ITEM_MISSING: &str = "Todo not found";
const ITEM_ELSEWHERE: &str = "Todo does not belong to this list";

fn check_name_pure(name: &str) -> Result<(), &'static str> {
    check_words_pure(name, 100, LIST_NAME_REQUIRED, LIST_NAME_TOO_LONG)
}

impl ListsOperation {
    pub const fn is_read_pure(&self) -> bool {
        matches!(self, Self::ReadLists | Self::ReadItems(_))
    }
}

impl ListsState {
    fn find_pure(&self, target: Target) -> Result<usize, &'static str> {
        match self
            .sheets
            .iter()
            .position(|sheet| sheet.id == Id::Known(target.id))
        {
            Some(index) => Ok(index),
            None if target.is_foreign => Err("Unauthorized access to list"),
            None => Err("List not found"),
        }
    }

    fn find_line_pure(&self, target: Target, id: i32) -> Result<(usize, usize), Vec<&'static str>> {
        let sheet = self.find_pure(target).map_err(|error| vec![error])?;
        let is_line = |line: &Line| line.id == Id::Known(id);
        if let Some(line) = self.sheets[sheet].lines.iter().position(is_line) {
            return Ok((sheet, line));
        }
        if self
            .sheets
            .iter()
            .any(|sheet| sheet.lines.iter().any(is_line))
        {
            return Err(vec![ITEM_ELSEWHERE]);
        }
        Err(vec![ITEM_MISSING, ITEM_ELSEWHERE])
    }

    fn ordered_pure(&self) -> Vec<(Id, String)> {
        let mut names: Vec<(Id, String)> = self
            .sheets
            .iter()
            .map(|sheet| (sheet.id, sheet.name.clone()))
            .collect();
        names.sort_by_key(|(_, name)| (name.to_lowercase(), name.clone()));
        names
    }

    fn change_pure(&self, sheet: usize, line: Option<usize>) -> ListsSuccess {
        let sheet = &self.sheets[sheet];
        let reply = match line {
            None => ListsReply::Deleted,
            Some(line) => ListsReply::Item(sheet.lines[line].clone(), at_pure(line)),
        };
        ListsSuccess {
            reply,
            change: Some((sheet.id, lists::model::ListAction::TodosUpdated)),
        }
    }

    fn list_pure(&self, sheet: usize, action: lists::model::ListAction) -> ListsSuccess {
        let sheet = &self.sheets[sheet];
        let reply = ListsReply::List(sheet.id, sheet.name.clone());
        ListsSuccess {
            reply,
            change: Some((sheet.id, action)),
        }
    }

    fn apply_to_lists(&mut self, operation: &ListsOperation) -> Outcome {
        let taken = "A list with this name already exists";
        match operation {
            ListsOperation::ReadLists => Ok(ListsSuccess {
                reply: ListsReply::Lists(self.ordered_pure()),
                change: None,
            }),
            ListsOperation::ReadItems(target) => {
                let lines = self.sheets[self.find_pure(*target)?].lines.clone();
                Ok(ListsSuccess {
                    reply: ListsReply::Items(lines),
                    change: None,
                })
            }
            ListsOperation::CreateList(name) => {
                check_name_pure(name)?;
                if self.sheets.iter().any(|sheet| sheet.name == *name) {
                    return Err(taken);
                }
                self.sheets.push(Sheet {
                    id: Id::New,
                    name: name.clone(),
                    lines: Vec::new(),
                });
                Ok(self.list_pure(self.sheets.len() - 1, lists::model::ListAction::ListCreated))
            }
            ListsOperation::RenameList(target, name) => {
                check_name_pure(name)?;
                let sheet = self.find_pure(*target)?;
                let mut others = self.sheets.iter().enumerate();
                if others.any(|(index, other)| index != sheet && other.name == *name) {
                    return Err(taken);
                }
                self.sheets[sheet].name.clone_from(name);
                Ok(self.list_pure(sheet, lists::model::ListAction::ListUpdated))
            }
            ListsOperation::DeleteList(target) => {
                let sheet = self.sheets.remove(self.find_pure(*target)?);
                let change = Some((sheet.id, lists::model::ListAction::ListDeleted));
                Ok(ListsSuccess {
                    reply: ListsReply::Deleted,
                    change,
                })
            }
            _ => unreachable!("item operations are handled before"),
        }
    }

    fn create_item(&mut self, target: Target, text: &str, position: Option<i32>) -> Outcome {
        check_item_text_pure(text)?;
        let sheet = self.find_pure(target)?;
        if position.is_some_and(|position| position < 0) {
            return Err(POSITION_NEGATIVE);
        }
        let lines = &mut self.sheets[sheet].lines;
        let index = position.map_or(usize::MAX, |position| index_pure(position.max(1) - 1));
        let index = index.min(lines.len());
        let line = Line {
            id: Id::New,
            text: text.to_owned(),
            is_done: false,
            done_at: None,
        };
        lines.insert(index, line);
        Ok(self.change_pure(sheet, Some(index)))
    }

    fn move_item(&mut self, sheet: usize, line: usize, position: i32) -> Outcome {
        if position < 0 {
            return Err(POSITION_NEGATIVE);
        }
        let lines = &mut self.sheets[sheet].lines;
        if index_pure(position) >= lines.len() {
            return Err(POSITION_OUT_OF_RANGE);
        }
        let moved = lines.remove(line);
        lines.insert(index_pure(position), moved);
        Ok(self.change_pure(sheet, Some(index_pure(position))))
    }

    fn complete_item(&mut self, sheet: usize, line: usize, is_done: bool) -> ListsSuccess {
        let lines = &mut self.sheets[sheet].lines;
        let moved = lines.remove(line);
        let first_done = lines
            .iter()
            .position(|line| line.is_done)
            .unwrap_or(lines.len());
        let done_at = is_done.then_some(When::Now);
        lines.insert(
            first_done,
            Line {
                is_done,
                done_at,
                ..moved
            },
        );
        self.change_pure(sheet, Some(first_done))
    }

    pub fn apply(&mut self, operation: &ListsOperation) -> Result<ListsSuccess, Vec<&'static str>> {
        let one = |error: &'static str| vec![error];
        match operation {
            ListsOperation::CreateItem(target, text, position) => {
                self.create_item(*target, text, *position).map_err(one)
            }
            ListsOperation::EditItem(target, id, text) => {
                check_item_text_pure(text).map_err(one)?;
                let (sheet, line) = self.find_line_pure(*target, *id)?;
                self.sheets[sheet].lines[line].text.clone_from(text);
                Ok(self.change_pure(sheet, Some(line)))
            }
            ListsOperation::MoveItem(target, id, position) => {
                let (sheet, line) = self.find_line_pure(*target, *id)?;
                self.move_item(sheet, line, *position).map_err(one)
            }
            ListsOperation::CompleteItem(target, id, is_done) => {
                let (sheet, line) = self.find_line_pure(*target, *id)?;
                Ok(self.complete_item(sheet, line, *is_done))
            }
            ListsOperation::DeleteItem(target, id) => {
                let (sheet, line) = self.find_line_pure(*target, *id)?;
                self.sheets[sheet].lines.remove(line);
                Ok(self.change_pure(sheet, None))
            }
            _ => self.apply_to_lists(operation).map_err(one),
        }
    }
}

pub fn line_pure(item: &lists::model::Item) -> Line {
    Line {
        id: Id::Known(item.id.expect("stored items have ids")),
        text: item.text.clone(),
        is_done: item.is_completed,
        done_at: item.completed_at.map(When::Known),
    }
}

pub fn state_pure(tables: &ListsTables, user_id: i32) -> ListsState {
    let owned = tables.lists.values().filter(|list| list.user_id == user_id);
    let sheets = owned.map(|list| {
        let mut items: Vec<&lists::model::Item> = tables
            .items
            .values()
            .filter(|item| item.list_id == list.id)
            .collect();
        items.sort_by_key(|item| item.position);
        Sheet {
            id: Id::Known(list.id),
            name: list.name.clone(),
            lines: items.into_iter().map(line_pure).collect(),
        }
    });
    ListsState {
        version: tables.versions.get(&user_id).copied().unwrap_or(0),
        sheets: sheets.collect(),
    }
}
