use chrono::{DateTime, Utc};
use foundation::fault::Fault;
use foundation::ordering::{
    insertion_index_pure, move_item_pure, position_at_pure, target_index_pure,
};
use std::collections::BTreeMap;

use crate::model::{Item, List};

pub fn ordered_pure(mut items: Vec<Item>) -> Vec<Item> {
    items.sort_by_key(|item| (item.list_id, item.position, item.id));
    items
}

pub fn lists_ordered_pure(mut lists: Vec<List>) -> Vec<List> {
    lists.sort_by_cached_key(|list| (list.name.to_lowercase(), list.name.clone(), list.id));
    lists
}

pub fn numbered_pure(mut items: Vec<Item>) -> Vec<Item> {
    for (index, item) in items.iter_mut().enumerate() {
        item.position = position_at_pure(index);
    }
    assert!(items.first().is_none_or(|item| item.position == 1));
    items
}

pub fn changed_pure(before: &[Item], after: &[Item]) -> Vec<Item> {
    let stored: BTreeMap<Option<i32>, &Item> = before.iter().map(|item| (item.id, item)).collect();
    let changed = after.iter().filter(|item| item.id.is_some());
    changed
        .filter(|item| stored.get(&item.id) != Some(item))
        .cloned()
        .collect()
}

pub fn insert_pure(
    mut items: Vec<Item>,
    item: Item,
    position: Option<i32>,
) -> Result<(Vec<Item>, usize), Fault> {
    let index = insertion_index_pure(position, items.len())?;
    assert!(index <= items.len());
    items.insert(index, item);
    Ok((numbered_pure(items), index))
}

pub fn reorder_pure(items: Vec<Item>, from: usize, position: i32) -> Result<Vec<Item>, Fault> {
    let to = target_index_pure(position, items.len())?;
    Ok(numbered_pure(move_item_pure(items, from, to)))
}

pub fn set_completed_pure(
    mut items: Vec<Item>,
    from: usize,
    completed_at: Option<DateTime<Utc>>,
) -> Vec<Item> {
    let mut item = items.remove(from);
    item.is_completed = completed_at.is_some();
    item.completed_at = completed_at;
    let index = items
        .iter()
        .position(|other| other.is_completed)
        .unwrap_or(items.len());
    items.insert(index, item);
    numbered_pure(items)
}
