use chrono::NaiveDate;
use foundation::fault::{Fault, public_message_pure};

use crate::models::kit::{Id, Matches, Window};
use crate::models::todos::Shown;
use crate::models::user::{
    Moment, Notice, Operation, Phase, Refusal, Reply, UserState, differences_pure, phases_pure,
    states_match_pure,
};

const VISITS_MAX: u32 = 10_000_000;

pub struct Batch {
    pub before: UserState,
    pub after: UserState,
    pub operations: Vec<(Operation, Result<Reply, Fault>)>,
    pub notices: Vec<Notice>,
    pub moments: Vec<Moment>,
    pub window: Window,
    pub is_database_failing: bool,
}

#[derive(Clone)]
struct Progress {
    phases_done: usize,
    moment: usize,
    is_over: bool,
}

#[derive(Clone)]
struct Node {
    state: UserState,
    progress: Vec<Progress>,
    notices: Vec<Notice>,
}

fn indexed_pure(shown: &Shown, series: &[Id]) -> Shown {
    let mut shown = shown.clone();
    shown.entry.series = shown.entry.series.map(|id| {
        let id = Id::Known(i32::try_from(id).expect("raw ids fit"));
        series
            .iter()
            .position(|known| *known == id)
            .expect("replies name stored recurring todos")
    });
    shown
}

fn readable_pure(reply: &Reply, after: &UserState) -> Reply {
    let series: Vec<Id> = after.todos.series.iter().map(|series| series.id).collect();
    match reply {
        Reply::Todos(todos, version) => Reply::Todos(
            todos
                .iter()
                .map(|shown| indexed_pure(shown, &series))
                .collect(),
            *version,
        ),
        Reply::Todo(Some(shown)) => Reply::Todo(Some(indexed_pure(shown, &series))),
        _ => reply.clone(),
    }
}

fn outcome_matches_pure(
    expected: &Result<Reply, Refusal>,
    actual: &Result<Reply, Fault>,
    window: &Window,
) -> bool {
    match (expected, actual) {
        (Ok(expected), Ok(actual)) => expected.matches_pure(actual, window),
        (Err(Refusal::Conflict), Err(Fault::Conflict)) => true,
        (Err(Refusal::Messages(messages)), Err(fault @ Fault::Rejected(_))) => {
            messages.contains(&public_message_pure(fault))
        }
        (_, Err(Fault::Internal(_))) => true,
        _ => false,
    }
}

fn notices_match_pure(expected: &[Notice], actual: &[Notice], window: &Window) -> bool {
    let mut left: Vec<&Notice> = actual.iter().collect();
    let all_found = expected.iter().all(|notice| {
        let found = left
            .iter()
            .position(|other| notice.matches_pure(other, window));
        found.map(|index| left.remove(index)).is_some()
    });
    all_found && left.is_empty()
}

fn advance_pure(batch: &Batch, node: &Node, index: usize, moment_index: usize) -> Option<Node> {
    let (operation, outcome) = &batch.operations[index];
    let mut next = node.clone();
    let progress = &mut next.progress[index];
    progress.moment = moment_index;
    let phase = phases_pure(operation)[progress.phases_done];
    progress.phases_done += 1;
    let moment = &batch.moments[moment_index];
    if phase != Phase::Whole {
        let notice = next.state.apply_phase(operation, phase, moment);
        next.notices.extend(notice);
        return Some(next);
    }
    progress.is_over = true;
    let (expected, notices) = next.state.apply(operation, moment);
    next.notices.extend(notices);
    outcome_matches_pure(&expected, outcome, &batch.window).then_some(next)
}

fn distinct_moments_pure(moments: &[Moment], operation: &Operation) -> Vec<usize> {
    let mut chosen: Vec<usize> = Vec::new();
    for (index, moment) in moments.iter().enumerate() {
        let is_same = |other: &usize| match operation {
            Operation::Lists(..) | Operation::Import(_) => true,
            Operation::Account(_) => moments[*other].now == moment.now,
            _ => moments[*other].today == moment.today,
        };
        if !chosen.iter().any(is_same) {
            chosen.push(index);
        }
    }
    chosen
}

fn successors_pure(batch: &Batch, node: &Node) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (index, (_, outcome)) in batch.operations.iter().enumerate() {
        let progress = &node.progress[index];
        if progress.is_over {
            continue;
        }
        let moments = if progress.phases_done > 0 {
            vec![progress.moment]
        } else {
            distinct_moments_pure(&batch.moments, &batch.operations[index].0)
        };
        nodes.extend(
            moments
                .into_iter()
                .filter_map(|moment| advance_pure(batch, node, index, moment)),
        );
        let is_abandoned = match outcome {
            Err(Fault::Internal(_)) => true,
            Err(Fault::Conflict) => batch.is_database_failing,
            _ => false,
        };
        if is_abandoned {
            let mut abandoned = node.clone();
            abandoned.progress[index].is_over = true;
            nodes.push(abandoned);
        }
    }
    nodes
}

pub fn check_pure(batch: &Batch) -> Result<(), String> {
    let readable = Batch {
        before: batch.before.clone(),
        after: batch.after.clone(),
        operations: batch
            .operations
            .iter()
            .map(|(operation, outcome)| {
                let outcome = outcome
                    .as_ref()
                    .map(|reply| readable_pure(reply, &batch.after));
                (operation.clone(), outcome.map_err(Clone::clone))
            })
            .collect(),
        notices: batch.notices.clone(),
        moments: batch.moments.clone(),
        window: batch.window,
        is_database_failing: batch.is_database_failing,
    };
    let progress = Progress {
        phases_done: 0,
        moment: 0,
        is_over: false,
    };
    let mut pending = vec![Node {
        state: batch.before.clone(),
        progress: vec![progress; batch.operations.len()],
        notices: Vec::new(),
    }];
    let mut closest: Option<Node> = None;
    for _ in 0..VISITS_MAX {
        let Some(node) = pending.pop() else {
            return Err(explain_pure(&readable, closest.as_ref()));
        };
        if node.progress.iter().all(|progress| progress.is_over) {
            if states_match_pure(&node.state, &batch.after, &batch.window)
                && notices_match_pure(&node.notices, &batch.notices, &batch.window)
            {
                return Ok(());
            }
            closest = Some(node);
            continue;
        }
        pending.extend(successors_pure(&readable, &node));
    }
    Err("the order search did not finish".to_owned())
}

fn explain_pure(batch: &Batch, closest: Option<&Node>) -> String {
    let dates: Vec<NaiveDate> = batch.moments.iter().map(|moment| moment.today).collect();
    let mut text = format!("todays {dates:?} window {:?}\n", batch.window);
    for (operation, outcome) in &batch.operations {
        text.push_str(&format!("operation {operation:?}\n  outcome {outcome:?}\n"));
    }
    if let Some(node) = closest {
        text.push_str(&differences_pure(&node.state, &batch.after, &batch.window));
        text.push_str(&format!(
            "expected {:?}\nactual {:?}\n",
            node.notices, batch.notices
        ));
        return text;
    }
    text.push_str("no order explains the replies\n");
    for moment in &batch.moments {
        for (operation, _) in &batch.operations {
            let mut state = batch.before.clone();
            for phase in phases_pure(operation)
                .iter()
                .filter(|phase| **phase != Phase::Whole)
            {
                state.apply_phase(operation, *phase, moment);
            }
            text.push_str(&format!(
                "alone it gives {:?}\n",
                state.apply(operation, moment).0
            ));
        }
    }
    text.push_str(&format!("before {:#?}\n", batch.before));
    text
}
