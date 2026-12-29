use chrono::NaiveDate;
use foundation::fault::Fault;
use std::collections::{BTreeMap, BTreeSet};

use crate::messages;
use crate::model::{
    Execution, ExecutionDetail, ExecutionStatus, HistoryEntry, Routine, Schedule, Step,
    StepCompletion, StepCounts, StepResult, StepStatus, count_pure, execution_status_name_pure,
};
use crate::steps::day_of_week_pure;

pub const RANGE_DAYS_MAX: i64 = 366;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepAnalytics {
    pub step_id: i32,
    pub text: String,
    pub completed_count: i32,
    pub skipped_count: i32,
    pub completion_rate: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Analytics {
    pub routine: Routine,
    pub calendar: BTreeMap<String, String>,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub completion_rate: f64,
    pub total_completions: i32,
    pub total_abandoned: i32,
    pub steps: Vec<StepAnalytics>,
}

pub struct AnalyticsInput {
    pub routine: Routine,
    pub range: Range,
    pub today: NaiveDate,
    pub executions: Vec<Execution>,
    pub schedules: Vec<Schedule>,
    pub completed_dates: Vec<NaiveDate>,
    pub steps: Vec<Step>,
    pub step_completions: Vec<StepCompletion>,
}

pub fn range_pure(start: NaiveDate, end: NaiveDate) -> Result<Range, Fault> {
    if end < start {
        return Err(Fault::rejected_pure(messages::DATES_REVERSED));
    }
    if end.signed_duration_since(start).num_days() + 1 > RANGE_DAYS_MAX {
        return Err(Fault::rejected_pure(messages::DATES_TOO_FAR_APART));
    }
    Ok(Range { start, end })
}

pub fn executions_ordered_pure(mut executions: Vec<Execution>) -> Vec<Execution> {
    executions.sort_by_key(|execution| (execution.date, execution.id));
    executions
}

fn percentage_pure(part: i32, whole: i32) -> f64 {
    assert!(part >= 0);
    assert!(whole >= 0);
    if whole == 0 {
        0.0
    } else {
        f64::from(part) * 100.0 / f64::from(whole)
    }
}

fn calendar_pure(executions: &[Execution]) -> BTreeMap<String, String> {
    let completed = execution_status_name_pure(ExecutionStatus::Completed);
    let mut calendar = BTreeMap::<String, String>::new();
    for execution in executions {
        let status = calendar.entry(execution.date.to_string()).or_default();
        if status != completed {
            execution_status_name_pure(execution.status).clone_into(status);
        }
    }
    calendar
}

fn scheduled_days_pure(range: Range, schedules: &[Schedule]) -> i32 {
    let days: BTreeSet<i32> = schedules
        .iter()
        .map(|schedule| schedule.day_of_week)
        .collect();
    let dates = range
        .start
        .iter_days()
        .take_while(|date| *date <= range.end);
    let count = dates.filter(|date| days.is_empty() || days.contains(&day_of_week_pure(*date)));
    i32::try_from(count.count()).expect("ranges are bounded")
}

pub fn current_streak_pure(completed: &BTreeSet<NaiveDate>, today: NaiveDate) -> i32 {
    let latest = if completed.contains(&today) {
        Some(today)
    } else {
        today.pred_opt()
    };
    let Some(latest) = latest else {
        return 0;
    };
    let run = std::iter::successors(Some(latest), NaiveDate::pred_opt)
        .take(completed.len())
        .take_while(|date| completed.contains(date));
    i32::try_from(run.count()).expect("streaks are bounded")
}

pub fn longest_streak_pure(completed: &BTreeSet<NaiveDate>) -> i32 {
    let mut longest = 0;
    let mut current = 0;
    let mut previous: Option<NaiveDate> = None;
    for date in completed {
        current = if previous == date.pred_opt() {
            current + 1
        } else {
            1
        };
        longest = longest.max(current);
        previous = Some(*date);
    }
    assert!(longest >= current);
    longest
}

fn count_status_pure(executions: &[Execution], status: ExecutionStatus) -> i32 {
    let count = executions
        .iter()
        .filter(|execution| execution.status == status)
        .count();
    i32::try_from(count).expect("executions are bounded")
}

fn step_analytics_pure(steps: Vec<Step>, completions: &[StepCompletion]) -> Vec<StepAnalytics> {
    let mut counts = BTreeMap::<i32, (i32, i32)>::new();
    for completion in completions {
        let (completed, skipped) = counts.entry(completion.step_id).or_default();
        match completion.status {
            StepStatus::Completed => *completed += 1,
            StepStatus::Skipped => *skipped += 1,
            StepStatus::Pending => {}
        }
    }
    let analytics = |step: Step| {
        let step_id = step.id.expect("stored steps have ids");
        let (completed_count, skipped_count) = counts.get(&step_id).copied().unwrap_or_default();
        StepAnalytics {
            step_id,
            text: step.text,
            completed_count,
            skipped_count,
            completion_rate: percentage_pure(completed_count, completed_count + skipped_count),
        }
    };
    steps.into_iter().map(analytics).collect()
}

pub fn analytics_pure(input: AnalyticsInput) -> Analytics {
    let executions = executions_ordered_pure(input.executions);
    let total_completions = count_status_pure(&executions, ExecutionStatus::Completed);
    let completed_ids: BTreeSet<Option<i32>> = executions
        .iter()
        .filter(|execution| execution.status == ExecutionStatus::Completed)
        .map(|execution| execution.id)
        .collect();
    let mut completions = input.step_completions;
    completions.retain(|item| completed_ids.contains(&Some(item.execution_id)));
    let dates: BTreeSet<NaiveDate> = input.completed_dates.into_iter().collect();
    let scheduled_days = scheduled_days_pure(input.range, &input.schedules);
    let analytics = Analytics {
        routine: input.routine,
        calendar: calendar_pure(&executions),
        current_streak: current_streak_pure(&dates, input.today),
        longest_streak: longest_streak_pure(&dates),
        completion_rate: percentage_pure(total_completions, scheduled_days),
        total_completions,
        total_abandoned: count_status_pure(&executions, ExecutionStatus::Abandoned),
        steps: step_analytics_pure(input.steps, &completions),
    };
    assert!(analytics.longest_streak >= analytics.current_streak);
    analytics
}

fn counts_pure<'items>(completions: impl Iterator<Item = &'items StepCompletion>) -> StepCounts {
    let mut counts = StepCounts {
        total: 0,
        completed: 0,
        skipped: 0,
    };
    for completion in completions {
        counts.total += 1;
        match completion.status {
            StepStatus::Completed => counts.completed += 1,
            StepStatus::Skipped => counts.skipped += 1,
            StepStatus::Pending => {}
        }
    }
    assert!(counts.completed + counts.skipped <= counts.total);
    counts
}

pub fn detail_pure(
    execution: Execution,
    routine_name: String,
    steps: &[Step],
    completions: &[StepCompletion],
) -> ExecutionDetail {
    let by_step: BTreeMap<Option<i32>, &StepCompletion> = completions
        .iter()
        .map(|item| (Some(item.step_id), item))
        .collect();
    let results: Vec<StepResult> = steps
        .iter()
        .filter_map(|step| {
            let completion = by_step.get(&step.id)?;
            Some(StepResult {
                completion: **completion,
                step: step.clone(),
            })
        })
        .collect();
    let counts = counts_pure(results.iter().map(|result| &result.completion));
    assert!(counts.total == count_pure(completions));
    ExecutionDetail {
        execution,
        routine_name,
        steps: results,
        counts,
    }
}

pub fn history_pure(
    executions: Vec<Execution>,
    completions: &[StepCompletion],
) -> Vec<HistoryEntry> {
    let mut groups = BTreeMap::<i32, Vec<&StepCompletion>>::new();
    for completion in completions {
        groups
            .entry(completion.execution_id)
            .or_default()
            .push(completion);
    }
    let entry = |execution: Execution| {
        let id = execution.id.expect("stored executions have ids");
        let group = groups.remove(&id).unwrap_or_default();
        HistoryEntry {
            execution,
            counts: counts_pure(group.into_iter()),
        }
    };
    executions_ordered_pure(executions)
        .into_iter()
        .map(entry)
        .collect()
}
