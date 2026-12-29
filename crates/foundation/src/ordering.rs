use crate::fault::Fault;

pub const POSITION_NEGATIVE: &str = "Position must be non-negative";
pub const POSITION_OUT_OF_RANGE: &str = "Position is out of range";

pub fn position_at_pure(index: usize) -> i32 {
    let position = i32::try_from(index).expect("ordered collections fit in i32") + 1;
    assert!(position > 0);
    position
}

pub fn insertion_index_pure(position: Option<i32>, count: usize) -> Result<usize, Fault> {
    let Some(position) = position else {
        return Ok(count);
    };
    if position < 0 {
        return Err(Fault::rejected_pure(POSITION_NEGATIVE));
    }
    let index = usize::try_from(position.max(1) - 1).expect("position is positive");
    Ok(index.min(count))
}

pub fn target_index_pure(position: i32, count: usize) -> Result<usize, Fault> {
    let Ok(index) = usize::try_from(position) else {
        return Err(Fault::rejected_pure(POSITION_NEGATIVE));
    };
    if index >= count {
        return Err(Fault::rejected_pure(POSITION_OUT_OF_RANGE));
    }
    Ok(index)
}

pub fn move_item_pure<Item>(mut items: Vec<Item>, from: usize, to: usize) -> Vec<Item> {
    assert!(from < items.len());
    assert!(to < items.len());
    let count = items.len();
    let item = items.remove(from);
    items.insert(to, item);
    assert!(items.len() == count);
    items
}
