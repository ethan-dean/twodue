use chrono::{DateTime, Days, NaiveDate, Utc};
use std::collections::{BTreeMap, BTreeSet};
use todos::model::RecurrenceType;

use crate::models::calendar::falls_on_pure;
use crate::models::kit::{
    Id, POSITION_NEGATIVE, POSITION_OUT_OF_RANGE, TEXT_REQUIRED, When, at_pure,
    check_item_text_pure, index_pure, matches_exactly, matches_fields,
};

matches_exactly!(RecurrenceType, Rolled, Change);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: Id,
    pub text: String,
    pub instance: NaiveDate,
    pub series: Option<usize>,
    pub is_done: bool,
    pub done_at: Option<When>,
    pub is_rolled: bool,
}

matches_fields!(Entry {
    id,
    text,
    instance,
    series,
    is_done,
    done_at,
    is_rolled
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub id: Id,
    pub text: String,
    pub recurrence: RecurrenceType,
    pub start: NaiveDate,
    pub end: Option<NaiveDate>,
}

matches_fields!(Series {
    id,
    text,
    recurrence,
    start,
    end
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rolled {
    pub date: NaiveDate,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodosState {
    pub days: BTreeMap<NaiveDate, Vec<Entry>>,
    pub series: Vec<Series>,
    pub skips: BTreeSet<(usize, NaiveDate)>,
    pub rolled: Option<Rolled>,
}

matches_fields!(TodosState {
    days,
    series,
    skips,
    rolled
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub date: NaiveDate,
    pub position: i32,
    pub is_virtual: bool,
    pub entry: Entry,
}

matches_fields!(Shown {
    date,
    position,
    is_virtual,
    entry
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Series,
    Day(NaiveDate),
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub id: i32,
    pub is_foreign: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Occurrence {
    pub series: Target,
    pub date: NaiveDate,
}

#[derive(Clone, Debug)]
pub enum TodosOperation {
    Create(String, NaiveDate, Option<i32>),
    EditText(Target, String),
    Move(Target, i32),
    Reschedule(Target, NaiveDate),
    Complete(Target),
    Uncomplete(Target),
    Delete(Target, bool),
    CompleteInstance(Occurrence),
    EditInstance(Occurrence, String),
    MoveInstance(Occurrence, i32),
    RescheduleInstance(Occurrence, NaiveDate),
    DeleteInstance(Occurrence, bool),
}

#[derive(Clone, Debug)]
pub struct Success {
    pub shown: Option<Shown>,
    pub changes: Vec<Change>,
}

type Outcome = Result<Success, &'static str>;

const TODO_MISSING: &str = "Todo not found";
const TODO_FOREIGN: &str = "Unauthorized access to todo";
const SERIES_MISSING: &str = "Recurring todo not found";
const SERIES_FOREIGN: &str = "Unauthorized access";

const PHRASES: [(&str, RecurrenceType); 5] = [
    ("every day", RecurrenceType::Daily),
    ("every week", RecurrenceType::Weekly),
    ("every other week", RecurrenceType::Biweekly),
    ("every month", RecurrenceType::Monthly),
    ("every year", RecurrenceType::Yearly),
];

fn recurrence_in_pure(text: &str) -> Option<(RecurrenceType, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    PHRASES.iter().find_map(|(phrase, recurrence)| {
        let count = phrase.split(' ').count();
        let start = words.len().checked_sub(count)?;
        if words[start..].join(" ").to_ascii_lowercase() != *phrase {
            return None;
        }
        if start == 0 && !text.starts_with(char::is_whitespace) {
            return None;
        }
        let mut kept = text.trim();
        for word in words[start..].iter().rev() {
            kept = kept
                .strip_suffix(word)
                .expect("the words end the text")
                .trim_end();
        }
        Some((*recurrence, kept.to_owned()))
    })
}

fn success_pure(shown: Shown, changes: Vec<Change>) -> Success {
    Success {
        shown: Some(shown),
        changes,
    }
}

impl TodosState {
    fn day_pure(&self, date: NaiveDate) -> Vec<Entry> {
        self.days.get(&date).cloned().unwrap_or_default()
    }

    fn put_day(&mut self, date: NaiveDate, entries: Vec<Entry>) {
        if entries.is_empty() {
            self.days.remove(&date);
        } else {
            self.days.insert(date, entries);
        }
    }

    fn entries_pure(&self) -> impl Iterator<Item = (NaiveDate, usize, &Entry)> {
        self.days.iter().flat_map(|(date, entries)| {
            entries
                .iter()
                .enumerate()
                .map(move |(index, entry)| (*date, index, entry))
        })
    }

    fn find_pure(&self, target: Target) -> Result<(NaiveDate, usize), &'static str> {
        let found = self
            .entries_pure()
            .find(|(_, _, entry)| entry.id == Id::Known(target.id));
        match found {
            Some((date, index, _)) => Ok((date, index)),
            None if target.is_foreign => Err(TODO_FOREIGN),
            None => Err(TODO_MISSING),
        }
    }

    fn find_series_pure(&self, target: Target) -> Result<usize, &'static str> {
        match self
            .series
            .iter()
            .position(|series| series.id == Id::Known(target.id))
        {
            Some(index) => Ok(index),
            None if target.is_foreign => Err(SERIES_FOREIGN),
            None => Err(SERIES_MISSING),
        }
    }

    fn stored_instance_pure(&self, series: usize, date: NaiveDate) -> Option<(NaiveDate, usize)> {
        let mut entries = self.entries_pure();
        let found =
            entries.find(|(_, _, item)| item.series == Some(series) && item.instance == date);
        found.map(|(date, index, _)| (date, index))
    }

    fn is_due_pure(&self, index: usize, date: NaiveDate) -> bool {
        let series = &self.series[index];
        series.end.is_none_or(|end| date <= end)
            && !self.skips.contains(&(index, date))
            && self.stored_instance_pure(index, date).is_none()
            && falls_on_pure(series.recurrence, series.start, date)
    }

    fn virtual_pure(&self, index: usize, date: NaiveDate) -> Entry {
        Entry {
            id: Id::New,
            text: self.series[index].text.clone(),
            instance: date,
            series: Some(index),
            is_done: false,
            done_at: None,
            is_rolled: false,
        }
    }

    fn virtuals_pure(&self, date: NaiveDate, today: NaiveDate) -> Vec<Entry> {
        if date < today {
            return Vec::new();
        }
        let due = (0..self.series.len()).filter(|index| self.is_due_pure(*index, date));
        due.map(|index| self.virtual_pure(index, date)).collect()
    }

    fn shown_pure(&self, date: NaiveDate, index: usize) -> Shown {
        let entry = self.days[&date][index].clone();
        Shown {
            date,
            position: at_pure(index),
            is_virtual: false,
            entry,
        }
    }

    pub fn read_pure(&self, start: NaiveDate, end: NaiveDate, today: NaiveDate) -> Vec<Shown> {
        let dates = start.iter_days().take_while(|date| *date <= end);
        dates
            .flat_map(|date| {
                let virtuals = self.virtuals_pure(date, today).into_iter();
                let virtuals = virtuals.map(move |entry| Shown {
                    date,
                    position: 0,
                    is_virtual: true,
                    entry,
                });
                let count = self.days.get(&date).map_or(0, Vec::len);
                virtuals.chain((0..count).map(move |index| self.shown_pure(date, index)))
            })
            .collect()
    }

    pub fn roll_over(&mut self, today: NaiveDate) {
        if self.rolled == Some(Rolled { date: today }) {
            return;
        }
        let due_today: Vec<usize> = (0..self.series.len())
            .filter(|index| self.is_active_pure(*index, today))
            .collect();
        let new_today = self.virtuals_pure(today, today);
        let past: Vec<NaiveDate> = self
            .days
            .range(..today)
            .map(|(date, _)| *date)
            .rev()
            .collect();
        let mut rolled = Vec::new();
        for date in past {
            let (unfinished, finished): (Vec<Entry>, Vec<Entry>) = self
                .day_pure(date)
                .into_iter()
                .partition(|entry| !entry.is_done);
            self.put_day(date, finished);
            let kept = unfinished
                .into_iter()
                .filter(|entry| entry.series.is_none_or(|index| !due_today.contains(&index)));
            rolled.extend(kept.map(|entry| Entry {
                is_rolled: true,
                ..entry
            }));
        }
        let mut current = self.day_pure(today);
        let mut recurring = new_today;
        while let Some(index) = current.iter().position(|entry| {
            !entry.is_done
                && entry.instance == today
                && entry.series.is_some_and(|index| due_today.contains(&index))
        }) {
            recurring.push(current.remove(index));
        }
        recurring.sort_by_key(|entry| entry.series);
        rolled.extend(recurring);
        rolled.extend(current);
        self.put_day(today, rolled);
        self.rolled = Some(Rolled { date: today });
    }

    fn is_active_pure(&self, index: usize, date: NaiveDate) -> bool {
        let series = &self.series[index];
        series.end.is_none_or(|end| date <= end)
            && !self.skips.contains(&(index, date))
            && falls_on_pure(series.recurrence, series.start, date)
    }

    fn create(
        &mut self,
        text: &str,
        date: NaiveDate,
        position: Option<i32>,
        today: NaiveDate,
    ) -> Outcome {
        check_item_text_pure(text)?;
        let recurrence = recurrence_in_pure(text);
        if recurrence.as_ref().is_some_and(|(_, kept)| kept.is_empty()) {
            return Err(TEXT_REQUIRED);
        }
        if position.is_some_and(|position| position < 0) {
            return Err(POSITION_NEGATIVE);
        }
        let virtuals = self.virtuals_pure(date, today);
        let mut entry = Entry {
            id: Id::New,
            text: text.to_owned(),
            instance: date,
            series: None,
            is_done: false,
            done_at: None,
            is_rolled: false,
        };
        let mut changes = vec![Change::Day(date)];
        if let Some((recurrence, kept)) = recurrence {
            entry.series = Some(self.start_series(&kept, recurrence, date));
            entry.text = kept;
            changes.insert(0, Change::Series);
            if date > today {
                let shown = Shown {
                    date,
                    position: 0,
                    is_virtual: true,
                    entry,
                };
                return Ok(success_pure(shown, vec![Change::Series]));
            }
        }
        let mut entries = self.day_pure(date);
        let mut index = position.map_or(usize::MAX, |position| index_pure(position.max(1) - 1));
        if position.is_some() && index < virtuals.len() {
            entries.splice(0..0, virtuals);
        } else if position.is_some() {
            index -= virtuals.len();
        }
        let index = index.min(entries.iter().filter(|entry| !entry.is_done).count());
        entries.insert(index, entry);
        self.put_day(date, entries);
        Ok(success_pure(self.shown_pure(date, index), changes))
    }

    fn start_series(&mut self, text: &str, recurrence: RecurrenceType, start: NaiveDate) -> usize {
        self.series.push(Series {
            id: Id::New,
            text: text.to_owned(),
            recurrence,
            start,
            end: None,
        });
        self.series.len() - 1
    }

    fn detach(&mut self, entry: &mut Entry) {
        if let Some(index) = entry.series.take() {
            self.skips.insert((index, entry.instance));
        }
    }

    fn edit_text(&mut self, target: Target, text: &str) -> Outcome {
        check_item_text_pure(text)?;
        let recurrence = recurrence_in_pure(text);
        if recurrence.as_ref().is_some_and(|(_, kept)| kept.is_empty()) {
            return Err(TEXT_REQUIRED);
        }
        let (date, index) = self.find_pure(target)?;
        let mut entries = self.day_pure(date);
        self.detach(&mut entries[index]);
        text.clone_into(&mut entries[index].text);
        let mut changes = vec![Change::Day(date)];
        if let Some((recurrence, kept)) = recurrence {
            entries[index].series = Some(self.start_series(&kept, recurrence, date));
            entries[index].text = kept;
            changes.insert(0, Change::Series);
        }
        self.put_day(date, entries);
        Ok(success_pure(self.shown_pure(date, index), changes))
    }

    fn finish_at(&mut self, date: NaiveDate, index: usize, is_done: bool) -> Success {
        let mut entries = self.day_pure(date);
        let entry = entries.remove(index);
        let done_at = is_done.then_some(When::Now);
        let boundary = entries.iter().filter(|entry| !entry.is_done).count();
        entries.insert(
            boundary,
            Entry {
                is_done,
                done_at,
                ..entry
            },
        );
        self.put_day(date, entries);
        success_pure(self.shown_pure(date, boundary), vec![Change::Day(date)])
    }

    fn reorder(
        &mut self,
        date: NaiveDate,
        virtuals: Vec<Entry>,
        index: usize,
        position: i32,
        everything: bool,
    ) -> Outcome {
        if position < 0 {
            return Err(POSITION_NEGATIVE);
        }
        let mut entries = self.day_pure(date);
        let offset = virtuals.len();
        let goal = index_pure(position);
        if goal >= offset + entries.len() {
            return Err(POSITION_OUT_OF_RANGE);
        }
        let boundary = offset + entries.iter().filter(|entry| !entry.is_done).count();
        if entries[index].is_done == (goal < boundary) {
            let shown = Some(self.shown_pure(date, index));
            return Ok(Success {
                shown,
                changes: Vec::new(),
            });
        }
        let (from, to) = if everything || goal < offset {
            entries.splice(0..0, virtuals);
            (offset + index, goal)
        } else {
            (index, goal - offset)
        };
        let entry = entries.remove(from);
        entries.insert(to, entry);
        self.put_day(date, entries);
        Ok(success_pure(
            self.shown_pure(date, to),
            vec![Change::Day(date)],
        ))
    }

    fn reschedule_from(&mut self, from: NaiveDate, index: usize, to: NaiveDate) -> Success {
        let mut source = self.day_pure(from);
        let mut entry = source.remove(index);
        self.put_day(from, source);
        self.detach(&mut entry);
        entry.is_rolled = false;
        let mut entries = self.day_pure(to);
        let boundary = entries.iter().filter(|entry| !entry.is_done).count();
        entries.insert(boundary, entry);
        self.put_day(to, entries);
        success_pure(
            self.shown_pure(to, boundary),
            vec![Change::Day(from), Change::Day(to)],
        )
    }

    fn remove(&mut self, date: NaiveDate, index: usize) -> Entry {
        let mut entries = self.day_pure(date);
        let entry = entries.remove(index);
        self.put_day(date, entries);
        entry
    }

    fn end_series(&mut self, index: usize, from: NaiveDate) -> Success {
        let end = from - Days::new(1);
        let series = &mut self.series[index];
        series.end = Some(series.end.map_or(end, |existing| existing.min(end)));
        for entries in self.days.values_mut() {
            entries
                .retain(|item| item.series != Some(index) || item.is_done || item.instance < from);
        }
        self.days.retain(|_, entries| !entries.is_empty());
        Success {
            shown: None,
            changes: vec![Change::Series],
        }
    }

    fn materialized(&mut self, occurrence: Occurrence) -> Result<(NaiveDate, usize), &'static str> {
        let index = self.find_series_pure(occurrence.series)?;
        if let Some(found) = self.stored_instance_pure(index, occurrence.date) {
            return Ok(found);
        }
        if !self.is_due_pure(index, occurrence.date) {
            return Err(SERIES_MISSING);
        }
        let mut entries = self.day_pure(occurrence.date);
        entries.insert(0, self.virtual_pure(index, occurrence.date));
        self.put_day(occurrence.date, entries);
        Ok((occurrence.date, 0))
    }

    fn edit_instance(&mut self, occurrence: Occurrence, text: &str, today: NaiveDate) -> Outcome {
        check_item_text_pure(text)?;
        let series = self.find_series_pure(occurrence.series)?;
        if let Some((date, index)) = self.stored_instance_pure(series, occurrence.date) {
            let mut entries = self.day_pure(date);
            self.detach(&mut entries[index]);
            text.clone_into(&mut entries[index].text);
            self.put_day(date, entries);
            return Ok(success_pure(
                self.shown_pure(date, index),
                vec![Change::Day(date)],
            ));
        }
        if !self.is_due_pure(series, occurrence.date) {
            return Err(SERIES_MISSING);
        }
        let date = occurrence.date;
        let mut entries = self.virtuals_pure(date, today);
        if entries.is_empty() {
            entries.push(self.virtual_pure(series, date));
        }
        let index = entries
            .iter()
            .position(|entry| entry.series == Some(series));
        let index = index.expect("the instance is due");
        self.detach(&mut entries[index]);
        text.clone_into(&mut entries[index].text);
        entries.extend(self.day_pure(date));
        self.put_day(date, entries);
        Ok(success_pure(
            self.shown_pure(date, index),
            vec![Change::Day(date)],
        ))
    }

    fn move_instance(
        &mut self,
        occurrence: Occurrence,
        position: i32,
        today: NaiveDate,
    ) -> Outcome {
        let before = self.clone();
        let (date, index) = self.materialized(occurrence)?;
        let virtuals = self.virtuals_pure(date, today);
        let plain = before
            .day_pure(date)
            .iter()
            .filter(|entry| entry.series.is_none())
            .count();
        let everything = date > today && position < at_pure(plain);
        let outcome = self.reorder(date, virtuals, index, position, everything);
        if outcome
            .as_ref()
            .map_or(true, |success| success.changes.is_empty())
        {
            let was_virtual =
                before.days.get(&date).map(Vec::len) != self.days.get(&date).map(Vec::len);
            *self = before;
            return outcome.map(|success| Success {
                shown: success.shown.map(|shown| Shown {
                    is_virtual: was_virtual,
                    position: if was_virtual { 0 } else { shown.position },
                    ..shown
                }),
                ..success
            });
        }
        outcome
    }

    pub fn apply(&mut self, operation: &TodosOperation, today: NaiveDate) -> Outcome {
        match operation {
            TodosOperation::Create(text, date, position) => {
                self.create(text, *date, *position, today)
            }
            TodosOperation::EditText(target, text) => self.edit_text(*target, text),
            TodosOperation::Move(target, position) => {
                let (date, index) = self.find_pure(*target)?;
                self.reorder(
                    date,
                    self.virtuals_pure(date, today),
                    index,
                    *position,
                    false,
                )
            }
            TodosOperation::Reschedule(target, to) => {
                let (date, index) = self.find_pure(*target)?;
                if date == *to {
                    let shown = Some(self.shown_pure(date, index));
                    return Ok(Success {
                        shown,
                        changes: Vec::new(),
                    });
                }
                Ok(self.reschedule_from(date, index, *to))
            }
            TodosOperation::Complete(target) => {
                let (date, index) = self.find_pure(*target)?;
                Ok(self.finish_at(date, index, true))
            }
            TodosOperation::Uncomplete(target) => {
                let (date, index) = self.find_pure(*target)?;
                Ok(self.finish_at(date, index, false))
            }
            TodosOperation::Delete(target, all_future) => self.delete(*target, *all_future),
            TodosOperation::CompleteInstance(occurrence) => {
                let (date, index) = self.materialized(*occurrence)?;
                Ok(self.finish_at(date, index, true))
            }
            TodosOperation::EditInstance(occurrence, text) => {
                self.edit_instance(*occurrence, text, today)
            }
            TodosOperation::MoveInstance(occurrence, position) => {
                self.move_instance(*occurrence, *position, today)
            }
            TodosOperation::RescheduleInstance(occurrence, to) => {
                let (date, index) = self.materialized(*occurrence)?;
                if date == *to {
                    let shown = self.shown_pure(date, index);
                    return Ok(success_pure(shown, vec![Change::Day(date)]));
                }
                Ok(self.reschedule_from(date, index, *to))
            }
            TodosOperation::DeleteInstance(occurrence, all_future) => {
                self.delete_instance(*occurrence, *all_future)
            }
        }
    }

    fn delete(&mut self, target: Target, all_future: bool) -> Outcome {
        let (date, index) = self.find_pure(target)?;
        let mut entry = self.remove(date, index);
        if let (true, Some(series)) = (all_future, entry.series) {
            return Ok(self.end_series(series, entry.instance));
        }
        self.detach(&mut entry);
        Ok(Success {
            shown: None,
            changes: vec![Change::Day(date)],
        })
    }

    fn delete_instance(&mut self, occurrence: Occurrence, all_future: bool) -> Outcome {
        let series = self.find_series_pure(occurrence.series)?;
        if all_future {
            return Ok(self.end_series(series, occurrence.date));
        }
        let mut date = occurrence.date;
        if let Some((day, index)) = self.stored_instance_pure(series, occurrence.date) {
            self.remove(day, index);
            date = day;
        }
        self.skips.insert((series, occurrence.date));
        Ok(Success {
            shown: None,
            changes: vec![Change::Day(date)],
        })
    }
}

pub fn state_pure(tables: &crate::stores::todos::TodosTables, user_id: i32) -> TodosState {
    let owned = tables
        .recurring
        .values()
        .filter(|(owner, _)| *owner == user_id);
    let series: Vec<Series> = owned
        .map(|(_, item)| Series {
            id: Id::Known(item.id),
            text: item.text.clone(),
            recurrence: item.recurrence,
            start: item.start_date,
            end: item.end_date,
        })
        .collect();
    let index = |id: i32| series.iter().position(|item| item.id == Id::Known(id));
    let mut todos: Vec<&todos::model::Todo> = tables
        .todos
        .values()
        .filter(|(owner, _)| *owner == user_id)
        .map(|(_, todo)| todo)
        .collect();
    todos.sort_by_key(|todo| (todo.assigned_date, todo.position));
    let mut days = BTreeMap::<NaiveDate, Vec<Entry>>::new();
    for todo in todos {
        let entry = entry_pure(todo, |id| index(id).expect("references are owned"));
        days.entry(todo.assigned_date).or_default().push(entry);
    }
    let skips = tables.skips.iter();
    let skips = skips
        .filter_map(|skip| Some((index(skip.recurring_todo_id)?, skip.date)))
        .collect();
    let rolled = tables.rollovers.get(&user_id).map(|rollover| Rolled {
        date: rollover.date,
    });
    TodosState {
        days,
        series,
        skips,
        rolled,
    }
}

pub fn entry_pure(todo: &todos::model::Todo, series: impl Fn(i32) -> usize) -> Entry {
    let known = |at: DateTime<Utc>| When::Known(at);
    Entry {
        id: Id::Known(todo.id.unwrap_or(i32::MAX)),
        text: todo.text.clone(),
        instance: todo.instance_date,
        series: todo.recurring_todo_id.map(series),
        is_done: todo.is_completed,
        done_at: todo.completed_at.map(known),
        is_rolled: todo.is_rolled_over,
    }
}
