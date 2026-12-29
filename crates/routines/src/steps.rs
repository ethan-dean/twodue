use chrono::{Datelike, NaiveDate, NaiveTime};
use foundation::fault::Fault;
use foundation::ordering::{
    insertion_index_pure, move_item_pure, position_at_pure, target_index_pure,
};
use foundation::text::is_too_long_pure;
use std::collections::{BTreeMap, BTreeSet};

use crate::messages;
use crate::model::{Routine, Schedule, Step, StepStatus};

pub fn routines_ordered_pure(mut routines: Vec<Routine>) -> Vec<Routine> {
    routines.sort_by_cached_key(|item| (item.name.to_lowercase(), item.name.clone(), item.id));
    routines
}

pub fn ordered_pure(mut steps: Vec<Step>) -> Vec<Step> {
    steps.sort_by_key(|step| (step.routine_id, step.position, step.id));
    steps
}

pub fn schedules_ordered_pure(mut schedules: Vec<Schedule>) -> Vec<Schedule> {
    schedules.sort_by_key(|schedule| (schedule.routine_id, schedule.day_of_week));
    schedules
}

pub fn numbered_pure(mut steps: Vec<Step>) -> Vec<Step> {
    for (index, step) in steps.iter_mut().enumerate() {
        step.position = position_at_pure(index);
    }
    assert!(steps.first().is_none_or(|step| step.position == 1));
    steps
}

pub fn changed_pure(before: &[Step], after: &[Step]) -> Vec<Step> {
    let stored: BTreeMap<Option<i32>, &Step> = before.iter().map(|step| (step.id, step)).collect();
    let changed = after.iter().filter(|step| step.id.is_some());
    changed
        .filter(|step| stored.get(&step.id) != Some(step))
        .cloned()
        .collect()
}

pub fn step_counts_pure(steps: &[Step]) -> BTreeMap<i32, i32> {
    let mut counts = BTreeMap::new();
    for step in steps {
        *counts.entry(step.routine_id).or_insert(0) += 1;
    }
    counts
}

pub fn insert_pure(
    mut steps: Vec<Step>,
    step: Step,
    position: Option<i32>,
) -> Result<(Vec<Step>, usize), Fault> {
    let index = insertion_index_pure(position, steps.len())?;
    assert!(index <= steps.len());
    steps.insert(index, step);
    Ok((numbered_pure(steps), index))
}

pub fn reorder_pure(steps: Vec<Step>, from: usize, position: i32) -> Result<Vec<Step>, Fault> {
    let to = target_index_pure(position, steps.len())?;
    Ok(numbered_pure(move_item_pure(steps, from, to)))
}

pub fn check_notes_pure(notes: Option<&str>) -> Result<(), Fault> {
    if notes.is_some_and(|notes| is_too_long_pure(notes, messages::NOTES_CHARACTERS_MAX)) {
        return Err(Fault::rejected_pure(messages::NOTES_TOO_LONG));
    }
    Ok(())
}

pub fn clean_notes_pure(notes: Option<String>) -> Option<String> {
    notes.map(|notes| notes.replace('\0', ""))
}

pub fn schedules_pure(
    routine_id: i32,
    entries: &[(i32, Option<NaiveTime>)],
) -> Result<Vec<Schedule>, Fault> {
    let mut days = BTreeSet::new();
    for (day_of_week, _) in entries {
        if !(0..=6).contains(day_of_week) {
            return Err(Fault::rejected_pure(messages::DAY_INVALID));
        }
        if !days.insert(*day_of_week) {
            return Err(Fault::rejected_pure(messages::DAY_REPEATED));
        }
    }
    let schedule = |(day_of_week, prompt_time): &(i32, Option<NaiveTime>)| Schedule {
        id: None,
        routine_id,
        day_of_week: *day_of_week,
        prompt_time: *prompt_time,
    };
    Ok(schedules_ordered_pure(
        entries.iter().map(schedule).collect(),
    ))
}

pub fn day_of_week_pure(date: NaiveDate) -> i32 {
    let day = i32::try_from(date.weekday().num_days_from_sunday()).expect("a week has 7 days");
    assert!(day < 7);
    day
}

pub fn action_pure(action: &str) -> Result<StepStatus, Fault> {
    if action.eq_ignore_ascii_case("complete") {
        return Ok(StepStatus::Completed);
    }
    if action.eq_ignore_ascii_case("skip") {
        return Ok(StepStatus::Skipped);
    }
    Err(Fault::rejected_pure(messages::ACTION_INVALID))
}
