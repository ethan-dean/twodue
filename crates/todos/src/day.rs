use chrono::{DateTime, NaiveDate, Utc};
use foundation::fault::Fault;
use foundation::ordering::{
    insertion_index_pure, move_item_pure, position_at_pure, target_index_pure,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Instance, Recurring, Todo, new_todo_pure};
use crate::recurrence::is_due_pure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Day {
    pub virtuals: Vec<Todo>,
    pub stored: Vec<Todo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    pub todos: Vec<Todo>,
    pub target: usize,
}

pub fn virtuals_pure(
    date: NaiveDate,
    recurring: &[Recurring],
    hidden: &BTreeSet<Instance>,
) -> Vec<Todo> {
    let mut due: Vec<&Recurring> = recurring
        .iter()
        .filter(|item| is_due_pure(item, date))
        .filter(|item| {
            !hidden.contains(&Instance {
                recurring_todo_id: item.id,
                date,
            })
        })
        .collect();
    due.sort_by_key(|item| item.id);
    due.into_iter()
        .map(|item| new_todo_pure(item.text.clone(), date, Some(item.id)))
        .collect()
}

pub fn sorted_pure(mut todos: Vec<Todo>) -> Vec<Todo> {
    todos.sort_by_key(|todo| (todo.is_completed, todo.position, todo.id));
    todos
}

pub fn numbered_pure(mut todos: Vec<Todo>) -> Vec<Todo> {
    for (index, todo) in todos.iter_mut().enumerate() {
        todo.position = position_at_pure(index);
    }
    assert!(todos.is_sorted_by_key(|todo| todo.is_completed));
    todos
}

pub fn changed_pure(before: &[Todo], after: &[Todo]) -> Vec<Todo> {
    let stored: BTreeMap<Option<i32>, &Todo> = before.iter().map(|todo| (todo.id, todo)).collect();
    assert!(!stored.contains_key(&None));
    after
        .iter()
        .filter(|todo| stored.get(&todo.id) != Some(todo))
        .cloned()
        .collect()
}

pub fn unfinished_count_pure(todos: &[Todo]) -> usize {
    let count = todos.iter().take_while(|todo| !todo.is_completed).count();
    assert!(todos[count..].iter().all(|todo| todo.is_completed));
    count
}

pub fn everything_pure(day: Day) -> Vec<Todo> {
    let mut todos = day.virtuals;
    todos.extend(day.stored);
    todos
}

pub fn arrange_pure(todos: Vec<Todo>, target: usize) -> Arrangement {
    assert!(target < todos.len());
    Arrangement {
        todos: numbered_pure(todos),
        target,
    }
}

pub fn create_pure(day: Day, todo: Todo, position: Option<i32>) -> Result<Arrangement, Fault> {
    assert!(!todo.is_completed);
    let virtual_count = day.virtuals.len();
    let displayed = insertion_index_pure(position, usize::MAX)?;
    let inside_virtuals = position.is_some() && displayed < virtual_count;
    let (mut todos, index) = if inside_virtuals {
        (everything_pure(day), displayed)
    } else {
        (day.stored, displayed.saturating_sub(virtual_count))
    };
    let index = index.min(unfinished_count_pure(&todos));
    todos.insert(index, todo);
    Ok(arrange_pure(todos, index))
}

pub fn complete_pure(arrangement: Arrangement, now: DateTime<Utc>) -> Arrangement {
    let Arrangement { mut todos, target } = arrangement;
    let mut todo = todos.remove(target);
    todo.is_completed = true;
    todo.completed_at = Some(now);
    let index = unfinished_count_pure(&todos);
    todos.insert(index, todo);
    arrange_pure(todos, index)
}

pub fn uncomplete_pure(arrangement: Arrangement) -> Arrangement {
    let Arrangement { mut todos, target } = arrangement;
    let mut todo = todos.remove(target);
    todo.is_completed = false;
    todo.completed_at = None;
    let index = unfinished_count_pure(&todos);
    todos.insert(index, todo);
    arrange_pure(todos, index)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reorder {
    Moved(Arrangement),
    Ignored,
}

pub fn reorder_pure(
    virtuals: Vec<Todo>,
    arrangement: Arrangement,
    materialize_all: bool,
    position: i32,
) -> Result<Reorder, Fault> {
    let Arrangement { todos, target } = arrangement;
    let virtual_count = virtuals.len();
    let displayed = target_index_pure(position, virtual_count + todos.len())?;
    let unfinished = virtual_count + unfinished_count_pure(&todos);
    if todos[target].is_completed != (displayed >= unfinished) {
        return Ok(Reorder::Ignored);
    }
    if materialize_all || displayed < virtual_count {
        let all = everything_pure(Day {
            virtuals,
            stored: todos,
        });
        let moved = move_item_pure(all, virtual_count + target, displayed);
        return Ok(Reorder::Moved(arrange_pure(moved, displayed)));
    }
    let index = displayed - virtual_count;
    let moved = move_item_pure(todos, target, index);
    Ok(Reorder::Moved(arrange_pure(moved, index)))
}

pub fn receive_pure(mut todos: Vec<Todo>, mut todo: Todo, date: NaiveDate) -> Arrangement {
    assert!(todo.assigned_date != date);
    todo.assigned_date = date;
    todo.is_rolled_over = false;
    let index = unfinished_count_pure(&todos);
    todos.insert(index, todo);
    arrange_pure(todos, index)
}

pub fn displayed_pure(mut todos: Vec<Todo>) -> Vec<Todo> {
    todos.sort_by_key(|todo| {
        (
            todo.assigned_date,
            todo.position,
            todo.is_completed,
            todo.id,
            todo.recurring_todo_id,
        )
    });
    todos
}
