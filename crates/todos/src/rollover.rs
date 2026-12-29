use chrono::NaiveDate;
use std::collections::BTreeSet;

use crate::day::{changed_pure, numbered_pure, sorted_pure};
use crate::model::{Recurring, Todo, new_todo_pure};
use crate::recurrence::is_due_pure;

pub struct RolloverInput {
    pub today: NaiveDate,
    pub past: Vec<Todo>,
    pub current: Vec<Todo>,
    pub recurring: Vec<Recurring>,
    pub skipped: BTreeSet<i32>,
    pub stored_today: BTreeSet<i32>,
}

pub struct RolloverResult {
    pub saved: Vec<Todo>,
    pub deleted: Vec<i32>,
}

pub fn rollover_pure(input: RolloverInput) -> RolloverResult {
    let today = input.today;
    assert!(input.past.iter().all(|todo| todo.assigned_date < today));
    assert!(input.current.iter().all(|todo| todo.assigned_date == today));
    let mut due: Vec<&Recurring> = input
        .recurring
        .iter()
        .filter(|item| is_due_pure(item, today) && !input.skipped.contains(&item.id))
        .collect();
    due.sort_by_key(|item| item.id);
    let due_ids: BTreeSet<i32> = due.iter().map(|item| item.id).collect();
    let (unfinished, finished): (Vec<Todo>, Vec<Todo>) = input
        .past
        .iter()
        .cloned()
        .partition(|todo| !todo.is_completed);
    let (replaced, mut rolled): (Vec<Todo>, Vec<Todo>) = unfinished.into_iter().partition(|todo| {
        todo.recurring_todo_id
            .is_some_and(|id| due_ids.contains(&id))
    });
    rolled.sort_by_key(|todo| {
        (
            std::cmp::Reverse(todo.assigned_date),
            todo.position,
            todo.id,
        )
    });
    for todo in &mut rolled {
        todo.assigned_date = today;
        todo.is_rolled_over = true;
    }
    let mut after = rolled;
    let mut current = sorted_pure(input.current.clone());
    for item in due {
        let is_existing = |todo: &Todo| {
            todo.recurring_todo_id == Some(item.id)
                && todo.instance_date == today
                && !todo.is_completed
        };
        let existing = current.iter().position(is_existing);
        if let Some(index) = existing {
            after.push(current.remove(index));
        } else if !input.stored_today.contains(&item.id) {
            after.push(new_todo_pure(item.text.clone(), today, Some(item.id)));
        }
    }
    after.extend(current);
    let mut saved = changed_pure(&input.current, &numbered_pure(after));
    let sources: BTreeSet<NaiveDate> = finished.iter().map(|todo| todo.assigned_date).collect();
    for date in sources {
        let remaining = finished
            .iter()
            .filter(|todo| todo.assigned_date == date)
            .cloned();
        let remaining = numbered_pure(sorted_pure(remaining.collect()));
        saved.extend(changed_pure(&finished, &remaining));
    }
    let deleted = replaced.iter().filter_map(|todo| todo.id).collect();
    RolloverResult { saved, deleted }
}
