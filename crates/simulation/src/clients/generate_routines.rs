use chrono::{Days, NaiveTime};
use routines::model::ExecutionStatus;

use crate::clients::generate::{
    Scene, number_pure, random_name, random_position, random_target, random_text,
};
use crate::engine::random::Random;
use crate::models::kit::Id;
use crate::models::routines::{Plan, RoutinesOperation};
use crate::models::todos::Target;

fn random_notes(random: &mut Random) -> Option<String> {
    match random.below(8) {
        0..=3 => None,
        4 => Some("n".repeat(10_001)),
        5 => Some("n".repeat(10_000)),
        _ => Some(format!("note {}", random.below(100))),
    }
}

fn random_run_target(random: &mut Random, scene: &Scene<'_>, plan: Option<&Plan>) -> Target {
    let runs = plan.map(|plan| plan.runs.as_slice()).unwrap_or_default();
    let active: Vec<i32> = runs
        .iter()
        .filter(|run| run.status == ExecutionStatus::InProgress)
        .map(|run| number_pure(run.id))
        .collect();
    if !active.is_empty() && random.chance(80) {
        return Target {
            id: active[0],
            is_foreign: false,
        };
    }
    let all: Vec<i32> = runs.iter().map(|run| number_pure(run.id)).collect();
    random_target(random, &all, scene.foreign.run)
}

fn random_entries(random: &mut Random) -> Vec<(i32, Option<NaiveTime>)> {
    let count = random.below(8);
    let is_careless = random.chance(20);
    (0..count)
        .map(|index| {
            let day = if is_careless {
                random.between(-1, 7)
            } else {
                i64::try_from(index % 7).expect("a week is short")
            };
            let hour = u32::try_from(random.below(24)).expect("a day is short");
            let time = NaiveTime::from_hms_opt(hour, 30, 0).filter(|_| random.chance(80));
            (i32::try_from(day).expect("a week is short"), time)
        })
        .collect()
}

fn random_step_operation(
    random: &mut Random,
    scene: &Scene<'_>,
    target: Target,
    steps: &[i32],
) -> RoutinesOperation {
    let step = random_target(random, steps, scene.foreign.step).id;
    let position = random_position(random, steps.len());
    match random.below(9) {
        0..=4 => {
            let position = random.chance(40).then_some(position);
            RoutinesOperation::AddStep(target, random_text(random), random_notes(random), position)
        }
        5 => RoutinesOperation::EditStep(target, step, random_text(random)),
        6 => RoutinesOperation::NoteStep(target, step, random_notes(random)),
        7 => RoutinesOperation::MoveStep(target, step, position),
        _ => RoutinesOperation::DeleteStep(target, step),
    }
}

fn random_read_operation(
    random: &mut Random,
    scene: &Scene<'_>,
    target: Target,
) -> RoutinesOperation {
    let length = *random.pick(&[0, 6, 30, 365, 366]);
    let end = scene.today - Days::new(random.below(2));
    let start = if random.chance(5) {
        end + Days::new(1)
    } else {
        end - Days::new(length)
    };
    match random.below(8) {
        0 => RoutinesOperation::ReadAll,
        1 => RoutinesOperation::Read(target),
        2..=3 => RoutinesOperation::Prompts,
        4 => RoutinesOperation::Active(target),
        5..=6 => RoutinesOperation::Analytics(target, start, end),
        _ => RoutinesOperation::History(target, start, end),
    }
}

pub fn random_routines_operation(random: &mut Random, scene: &Scene<'_>) -> RoutinesOperation {
    let plans = &scene.state.routines.plans;
    let own: Vec<i32> = plans.iter().map(|plan| number_pure(plan.id)).collect();
    let target = random_target(random, &own, scene.foreign.routine);
    let plan = plans.iter().find(|plan| plan.id == Id::Known(target.id));
    let elsewhere = random.chance(10);
    let steps: Vec<i32> = plans
        .iter()
        .filter(|other| elsewhere || other.id == Id::Known(target.id))
        .flat_map(|plan| plan.stages.iter().map(|stage| number_pure(stage.id)))
        .collect();
    if own.len() < 2 && random.chance(40) {
        return RoutinesOperation::Create(random_name(random, 255));
    }
    match random.below(40) {
        0..=2 => RoutinesOperation::Create(random_name(random, 255)),
        3 => RoutinesOperation::Rename(target, random_name(random, 255)),
        4 if random.chance(50) => RoutinesOperation::Delete(target),
        4..=12 => random_step_operation(random, scene, target, &steps),
        13..=14 => RoutinesOperation::Schedule(target, random_entries(random)),
        15 => RoutinesOperation::Dismiss(target),
        16..=20 => RoutinesOperation::Start(target),
        21..=22 => {
            let mut chosen = steps;
            chosen.retain(|_| random.chance(50));
            RoutinesOperation::QuickComplete(target, chosen)
        }
        23..=27 => {
            let run = random_run_target(random, scene, plan);
            let step = random_target(random, &steps, scene.foreign.step).id;
            let action = *random.pick(&["complete", "SKIP", "Complete", "skip", "", "other"]);
            RoutinesOperation::Mark(run, step, action.to_owned())
        }
        28..=30 => {
            let run = random_run_target(random, scene, plan);
            let status = *random.pick(&[ExecutionStatus::Completed, ExecutionStatus::Abandoned]);
            RoutinesOperation::End(run, status)
        }
        _ => random_read_operation(random, scene, target),
    }
}
