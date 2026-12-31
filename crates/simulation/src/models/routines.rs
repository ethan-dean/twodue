use chrono::{Days, NaiveDate, NaiveTime};
use routines::model::{
    Execution, ExecutionStatus, Routine, RoutineAction, Step, StepCompletion, StepStatus,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::models::calendar::weekday_pure;
use crate::models::kit::{
    ACTION_REQUIRED, DAY_OUT_OF_RANGE, DAY_REPEATED, Id, Matches, NAME_REQUIRED, NAME_TOO_LONG,
    NOTES_TOO_LONG, POSITION_NEGATIVE, POSITION_OUT_OF_RANGE, When, Window, at_pure,
    check_item_text_pure, check_words_pure, index_pure, matches_exactly, matches_fields,
};
use crate::models::todos::Target;
use crate::stores::routines::RoutinesTables;

matches_exactly!(RoutineAction, StepStatus, ExecutionStatus);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub id: Id,
    pub text: String,
    pub notes: Option<String>,
}

matches_fields!(Stage { id, text, notes });

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub id: Id,
    pub status: StepStatus,
    pub at: Option<When>,
}

matches_fields!(Mark { id, status, at });

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: Id,
    pub date: NaiveDate,
    pub started: When,
    pub ended: Option<When>,
    pub status: ExecutionStatus,
    pub marks: Vec<Option<Mark>>,
}

matches_fields!(Run {
    id,
    date,
    started,
    ended,
    status,
    marks
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub id: Id,
    pub name: String,
    pub stages: Vec<Stage>,
    pub schedule: BTreeMap<i32, Option<NaiveTime>>,
    pub runs: Vec<Run>,
    pub dismissed: BTreeSet<NaiveDate>,
}

matches_fields!(Plan {
    id,
    name,
    stages,
    schedule,
    runs,
    dismissed
});

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoutinesState {
    pub version: i32,
    pub plans: Vec<Plan>,
}

matches_fields!(RoutinesState { version, plans });

#[derive(Clone, Debug)]
pub enum RoutinesOperation {
    ReadAll,
    Read(Target),
    Prompts,
    Active(Target),
    Analytics(Target, NaiveDate, NaiveDate),
    History(Target, NaiveDate, NaiveDate),
    Create(String),
    Rename(Target, String),
    Delete(Target),
    AddStep(Target, String, Option<String>, Option<i32>),
    EditStep(Target, i32, String),
    NoteStep(Target, i32, Option<String>),
    MoveStep(Target, i32, i32),
    DeleteStep(Target, i32),
    Schedule(Target, Vec<(i32, Option<NaiveTime>)>),
    Dismiss(Target),
    Start(Target),
    QuickComplete(Target, Vec<i32>),
    Mark(Target, i32, String),
    End(Target, ExecutionStatus),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub calendar: BTreeMap<String, String>,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub rate: f64,
    pub completions: i32,
    pub abandoned: i32,
    pub steps: Vec<(i32, i32, f64)>,
}

#[derive(Clone, Debug)]
pub enum RoutinesReply {
    Nothing,
    Summaries(Vec<(Id, String, i32)>),
    Prompts(Vec<(Id, i32, Option<NaiveTime>)>),
    Detail(Plan),
    Summary(Id, String, i32),
    Step(Stage, i32),
    Schedule(BTreeMap<i32, Option<NaiveTime>>),
    Run(Option<Run>),
    Mark(Mark),
    Report(Report),
    History(Vec<(Run, [i32; 3])>),
}

#[derive(Clone, Debug)]
pub struct RoutinesSuccess {
    pub reply: RoutinesReply,
    pub change: Option<(Id, RoutineAction)>,
}

type Outcome = Result<RoutinesSuccess, Vec<&'static str>>;

fn rows_match_pure<Row>(
    expected: &[Row],
    actual: &[Row],
    is_same: impl Fn(&Row, &Row) -> bool,
) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|(row, other)| is_same(row, other))
}

impl Matches for RoutinesReply {
    fn matches_pure(&self, actual: &Self, window: &Window) -> bool {
        match (self, actual) {
            (Self::Nothing, Self::Nothing) => true,
            (Self::Summaries(expected), Self::Summaries(actual)) => {
                rows_match_pure(expected, actual, |row, other| {
                    row.0.matches_pure(&other.0, window) && row.1 == other.1 && row.2 == other.2
                })
            }
            (Self::Prompts(expected), Self::Prompts(actual)) => {
                rows_match_pure(expected, actual, |row, other| {
                    row.0.matches_pure(&other.0, window) && row.1 == other.1 && row.2 == other.2
                })
            }
            (Self::Detail(expected), Self::Detail(actual)) => {
                expected.id.matches_pure(&actual.id, window)
                    && expected.name == actual.name
                    && expected.stages.matches_pure(&actual.stages, window)
                    && expected.schedule == actual.schedule
            }
            (Self::Summary(id, name, count), Self::Summary(other_id, other_name, other_count)) => {
                id.matches_pure(other_id, window) && name == other_name && count == other_count
            }
            (Self::Step(stage, position), Self::Step(other, other_position)) => {
                stage.matches_pure(other, window) && position == other_position
            }
            (Self::Schedule(expected), Self::Schedule(actual)) => expected == actual,
            (Self::Run(expected), Self::Run(actual)) => expected
                .as_ref()
                .map(marked_pure)
                .matches_pure(actual, window),
            (Self::Mark(expected), Self::Mark(actual)) => expected.matches_pure(actual, window),
            (Self::Report(expected), Self::Report(actual)) => expected == actual,
            (Self::History(expected), Self::History(actual)) => {
                rows_match_pure(expected, actual, |row, other| {
                    let run = Run {
                        marks: Vec::new(),
                        ..row.0.clone()
                    };
                    run.matches_pure(&other.0, window) && row.1 == other.1
                })
            }
            _ => false,
        }
    }
}

fn marked_pure(run: &Run) -> Run {
    let marks = run
        .marks
        .iter()
        .filter(|mark| mark.is_some())
        .cloned()
        .collect();
    Run {
        marks,
        ..run.clone()
    }
}

fn check_name_pure(name: &str) -> Result<(), Vec<&'static str>> {
    check_words_pure(name, 255, NAME_REQUIRED, NAME_TOO_LONG).map_err(|error| vec![error])
}

fn check_text_pure(text: &str) -> Result<(), Vec<&'static str>> {
    check_item_text_pure(text).map_err(|error| vec![error])
}

fn check_notes_pure(notes: Option<&String>) -> Result<(), Vec<&'static str>> {
    if notes.is_some_and(|notes| notes.chars().count() > 10_000) {
        return Err(vec![NOTES_TOO_LONG]);
    }
    Ok(())
}

fn check_range_pure(start: NaiveDate, end: NaiveDate) -> Result<(), Vec<&'static str>> {
    if end < start {
        return Err(vec!["End date must not be before start date"]);
    }
    if (end - start).num_days() > 365 {
        return Err(vec!["Date range must be at most 366 days"]);
    }
    Ok(())
}

fn counts_pure(run: &Run) -> [i32; 3] {
    let of = |status: Option<StepStatus>| {
        let marks = run.marks.iter().flatten();
        let count = marks
            .filter(|mark| status.is_none_or(|status| mark.status == status))
            .count();
        i32::try_from(count).expect("runs are small")
    };
    [
        of(None),
        of(Some(StepStatus::Completed)),
        of(Some(StepStatus::Skipped)),
    ]
}

fn percent_pure(part: i32, whole: i32) -> f64 {
    if whole == 0 {
        0.0
    } else {
        f64::from(part) * 100.0 / f64::from(whole)
    }
}

impl Plan {
    fn completed_on_pure(&self, date: NaiveDate) -> bool {
        self.runs
            .iter()
            .any(|run| run.date == date && run.status == ExecutionStatus::Completed)
    }

    fn streak_back_pure(&self, from: NaiveDate) -> i32 {
        let days = std::iter::successors(Some(from), NaiveDate::pred_opt);
        let count = days.take_while(|day| self.completed_on_pure(*day)).count();
        i32::try_from(count).expect("streaks are small")
    }

    fn day_status_pure(&self, date: NaiveDate) -> Option<String> {
        if self.completed_on_pure(date) {
            return Some("COMPLETED".to_owned());
        }
        let last = self.runs.iter().rfind(|run| run.date == date)?;
        let is_active = last.status == ExecutionStatus::InProgress;
        Some(
            if is_active {
                "IN_PROGRESS"
            } else {
                "ABANDONED"
            }
            .to_owned(),
        )
    }

    fn report_pure(&self, start: NaiveDate, end: NaiveDate, today: NaiveDate) -> Report {
        let days: Vec<NaiveDate> = start.iter_days().take_while(|day| *day <= end).collect();
        let within = |status| {
            let runs = self
                .runs
                .iter()
                .filter(|run| (start..=end).contains(&run.date));
            runs.filter(move |run| run.status == status)
        };
        let is_planned = |day: &&NaiveDate| {
            self.schedule.is_empty() || self.schedule.contains_key(&weekday_pure(**day))
        };
        let count = |count: usize| i32::try_from(count).expect("reports are small");
        let completions = count(within(ExecutionStatus::Completed).count());
        let steps = (0..self.stages.len()).map(|index| {
            let marks =
                within(ExecutionStatus::Completed).filter_map(|run| run.marks[index].clone());
            let marks: Vec<StepStatus> = marks.map(|mark| mark.status).collect();
            let of = |status| count(marks.iter().filter(|mark| **mark == status).count());
            let (done, skipped) = (of(StepStatus::Completed), of(StepStatus::Skipped));
            (done, skipped, percent_pure(done, done + skipped))
        });
        let today_or_before = [today, today - Days::new(1)];
        let current = today_or_before.map(|day| self.streak_back_pure(day));
        Report {
            calendar: days
                .iter()
                .filter_map(|day| Some((day.to_string(), self.day_status_pure(*day)?)))
                .collect(),
            current_streak: if current[0] > 0 {
                current[0]
            } else {
                current[1]
            },
            longest_streak: self
                .runs
                .iter()
                .map(|run| self.streak_back_pure(run.date))
                .max()
                .unwrap_or(0),
            rate: percent_pure(completions, count(days.iter().filter(is_planned).count())),
            completions,
            abandoned: count(within(ExecutionStatus::Abandoned).count()),
            steps: steps.collect(),
        }
    }

    fn summary_pure(&self) -> RoutinesReply {
        let count = i32::try_from(self.stages.len()).expect("plans are small");
        RoutinesReply::Summary(self.id, self.name.clone(), count)
    }

    fn new_run_pure(&self, date: NaiveDate, status: ExecutionStatus) -> Run {
        let ended = (status == ExecutionStatus::Completed).then_some(When::Now);
        let mark = Mark {
            id: Id::New,
            status: StepStatus::Pending,
            at: ended,
        };
        let marks = vec![Some(mark); self.stages.len()];
        Run {
            id: Id::New,
            date,
            started: When::Now,
            ended,
            status,
            marks,
        }
    }

    fn active_pure(&self) -> Option<usize> {
        self.runs
            .iter()
            .position(|run| run.status == ExecutionStatus::InProgress)
    }
}

impl RoutinesOperation {
    pub const fn is_read_pure(&self) -> bool {
        matches!(
            self,
            Self::ReadAll
                | Self::Read(_)
                | Self::Prompts
                | Self::Active(_)
                | Self::Analytics(..)
                | Self::History(..)
        )
    }
}

impl RoutinesState {
    fn find_pure(&self, target: Target) -> Result<usize, Vec<&'static str>> {
        match self
            .plans
            .iter()
            .position(|plan| plan.id == Id::Known(target.id))
        {
            Some(index) => Ok(index),
            None if target.is_foreign => Err(vec!["Unauthorized access to routine"]),
            None => Err(vec!["Routine not found"]),
        }
    }

    fn find_step_pure(&self, target: Target, id: i32) -> Result<(usize, usize), Vec<&'static str>> {
        let plan = self.find_pure(target)?;
        let is_step = |stage: &Stage| stage.id == Id::Known(id);
        if let Some(step) = self.plans[plan].stages.iter().position(is_step) {
            return Ok((plan, step));
        }
        let elsewhere = "Step does not belong to this routine";
        if self
            .plans
            .iter()
            .any(|plan| plan.stages.iter().any(is_step))
        {
            return Err(vec![elsewhere]);
        }
        Err(vec!["Step not found", elsewhere])
    }

    fn find_run_pure(&self, target: Target) -> Result<(usize, usize), Vec<&'static str>> {
        for (index, plan) in self.plans.iter().enumerate() {
            if let Some(run) = plan
                .runs
                .iter()
                .position(|run| run.id == Id::Known(target.id))
            {
                return Ok((index, run));
            }
        }
        if target.is_foreign {
            return Err(vec![
                "Unauthorized access to completion",
                "Completion not found",
            ]);
        }
        Err(vec!["Completion not found"])
    }

    fn done_pure(
        &self,
        plan: usize,
        reply: RoutinesReply,
        action: RoutineAction,
    ) -> RoutinesSuccess {
        RoutinesSuccess {
            reply,
            change: Some((self.plans[plan].id, action)),
        }
    }

    fn check_free_pure(&self, name: &str, except: Option<usize>) -> Result<(), Vec<&'static str>> {
        let mut others = self.plans.iter().enumerate();
        if others.any(|(index, plan)| Some(index) != except && plan.name == name) {
            return Err(vec!["A routine with this name already exists"]);
        }
        Ok(())
    }

    fn by_name_pure(&self) -> Vec<&Plan> {
        let mut plans: Vec<&Plan> = self.plans.iter().collect();
        plans.sort_by_key(|plan| (plan.name.to_lowercase(), plan.name.clone()));
        plans
    }

    fn read_pure(&self, operation: &RoutinesOperation, today: NaiveDate) -> Outcome {
        let count = |plan: &Plan| i32::try_from(plan.stages.len()).expect("plans are small");
        let reply = match operation {
            RoutinesOperation::ReadAll => {
                let plans = self.by_name_pure().into_iter();
                let row = |plan: &Plan| (plan.id, plan.name.clone(), count(plan));
                RoutinesReply::Summaries(plans.map(row).collect())
            }
            RoutinesOperation::Read(target) => {
                RoutinesReply::Detail(self.plans[self.find_pure(*target)?].clone())
            }
            RoutinesOperation::Prompts => {
                let plans = self.by_name_pure().into_iter().filter_map(|plan| {
                    let time = plan.schedule.get(&weekday_pure(today)).copied().flatten()?;
                    let is_hidden =
                        plan.dismissed.contains(&today) || plan.completed_on_pure(today);
                    (!is_hidden).then(|| (plan.id, count(plan), Some(time)))
                });
                RoutinesReply::Prompts(plans.collect())
            }
            RoutinesOperation::Active(target) => {
                let plan = &self.plans[self.find_pure(*target)?];
                RoutinesReply::Run(plan.active_pure().map(|run| plan.runs[run].clone()))
            }
            RoutinesOperation::Analytics(target, start, end) => {
                check_range_pure(*start, *end)?;
                let plan = &self.plans[self.find_pure(*target)?];
                RoutinesReply::Report(plan.report_pure(*start, *end, today))
            }
            RoutinesOperation::History(target, start, end) => {
                check_range_pure(*start, *end)?;
                let plan = &self.plans[self.find_pure(*target)?];
                let runs = plan
                    .runs
                    .iter()
                    .filter(|run| (*start..=*end).contains(&run.date));
                let mut runs: Vec<Run> = runs.cloned().collect();
                runs.sort_by_key(|run| run.date);
                let rows = runs.into_iter().map(|run| {
                    let counts = counts_pure(&run);
                    (run, counts)
                });
                RoutinesReply::History(rows.collect())
            }
            _ => unreachable!("changes are handled elsewhere"),
        };
        Ok(RoutinesSuccess {
            reply,
            change: None,
        })
    }

    fn apply_to_plan(&mut self, operation: &RoutinesOperation, today: NaiveDate) -> Outcome {
        match operation {
            RoutinesOperation::Create(name) => {
                check_name_pure(name)?;
                self.check_free_pure(name, None)?;
                self.plans.push(Plan {
                    id: Id::New,
                    name: name.clone(),
                    stages: Vec::new(),
                    schedule: BTreeMap::new(),
                    runs: Vec::new(),
                    dismissed: BTreeSet::new(),
                });
                let plan = self.plans.len() - 1;
                let reply = self.plans[plan].summary_pure();
                Ok(self.done_pure(plan, reply, RoutineAction::RoutineCreated))
            }
            RoutinesOperation::Rename(target, name) => {
                check_name_pure(name)?;
                let plan = self.find_pure(*target)?;
                self.check_free_pure(name, Some(plan))?;
                self.plans[plan].name.clone_from(name);
                let reply = self.plans[plan].summary_pure();
                Ok(self.done_pure(plan, reply, RoutineAction::RoutineUpdated))
            }
            RoutinesOperation::Delete(target) => {
                let plan = self.plans.remove(self.find_pure(*target)?);
                let change = Some((plan.id, RoutineAction::RoutineDeleted));
                Ok(RoutinesSuccess {
                    reply: RoutinesReply::Nothing,
                    change,
                })
            }
            RoutinesOperation::Schedule(target, entries) => self.schedule(*target, entries),
            RoutinesOperation::Dismiss(target) => {
                let plan = self.find_pure(*target)?;
                let oldest = today - Days::new(2);
                self.plans[plan].dismissed.retain(|day| *day >= oldest);
                self.plans[plan].dismissed.insert(today);
                Ok(self.done_pure(plan, RoutinesReply::Nothing, RoutineAction::PromptDismissed))
            }
            _ => self.apply_to_run(operation, today),
        }
    }

    fn schedule(&mut self, target: Target, entries: &[(i32, Option<NaiveTime>)]) -> Outcome {
        let mut schedule = BTreeMap::new();
        for (day, time) in entries {
            if *day < 0 || *day > 6 {
                return Err(vec![DAY_OUT_OF_RANGE]);
            }
            if schedule.insert(*day, *time).is_some() {
                return Err(vec![DAY_REPEATED]);
            }
        }
        let plan = self.find_pure(target)?;
        self.plans[plan].schedule.clone_from(&schedule);
        Ok(self.done_pure(
            plan,
            RoutinesReply::Schedule(schedule),
            RoutineAction::RoutineUpdated,
        ))
    }

    fn apply_to_run(&mut self, operation: &RoutinesOperation, today: NaiveDate) -> Outcome {
        match operation {
            RoutinesOperation::Start(target) => {
                let plan = self.find_pure(*target)?;
                if let Some(run) = self.plans[plan].active_pure() {
                    let reply = RoutinesReply::Run(Some(self.plans[plan].runs[run].clone()));
                    return Ok(self.done_pure(plan, reply, RoutineAction::ExecutionStarted));
                }
                let run = self.plans[plan].new_run_pure(today, ExecutionStatus::InProgress);
                self.plans[plan].runs.push(run.clone());
                let reply = RoutinesReply::Run(Some(run));
                Ok(self.done_pure(plan, reply, RoutineAction::ExecutionStarted))
            }
            RoutinesOperation::QuickComplete(target, chosen) => {
                self.quick_complete(*target, chosen, today)
            }
            RoutinesOperation::Mark(target, step, action) => self.mark(*target, *step, action),
            RoutinesOperation::End(target, status) => {
                let (plan, run) = self.find_run_pure(*target)?;
                let run = &mut self.plans[plan].runs[run];
                if run.status != ExecutionStatus::InProgress {
                    return Err(vec!["Routine is already finished"]);
                }
                run.status = *status;
                run.ended = Some(When::Now);
                let reply = RoutinesReply::Run(Some(run.clone()));
                let is_completed = *status == ExecutionStatus::Completed;
                let completed = RoutineAction::ExecutionCompleted;
                let action = if is_completed {
                    completed
                } else {
                    RoutineAction::ExecutionAbandoned
                };
                Ok(self.done_pure(plan, reply, action))
            }
            _ => unreachable!("every operation is handled"),
        }
    }

    fn quick_complete(&mut self, target: Target, chosen: &[i32], today: NaiveDate) -> Outcome {
        let index = self.find_pure(target)?;
        let plan = &mut self.plans[index];
        if plan.completed_on_pure(today) {
            return Err(vec!["Routine already completed today"]);
        }
        if let Some(run) = plan.active_pure() {
            plan.runs[run].status = ExecutionStatus::Abandoned;
            plan.runs[run].ended = Some(When::Now);
        }
        let mut run = plan.new_run_pure(today, ExecutionStatus::Completed);
        for (stage, mark) in plan.stages.iter().zip(&mut run.marks) {
            let is_chosen = chosen.is_empty() || chosen.iter().any(|id| stage.id == Id::Known(*id));
            let mark = mark.as_mut().expect("new runs mark every step");
            mark.status = if is_chosen {
                StepStatus::Completed
            } else {
                StepStatus::Skipped
            };
        }
        plan.runs.push(run.clone());
        let reply = RoutinesReply::Run(Some(run));
        Ok(self.done_pure(index, reply, RoutineAction::ExecutionCompleted))
    }

    fn mark(&mut self, target: Target, step: i32, action: &str) -> Outcome {
        if action.trim().is_empty() {
            return Err(vec![ACTION_REQUIRED]);
        }
        let (plan, run) = self.find_run_pure(target)?;
        if self.plans[plan].runs[run].status != ExecutionStatus::InProgress {
            return Err(vec!["Cannot modify a finished routine execution"]);
        }
        let stages = &self.plans[plan].stages;
        let stage = stages.iter().position(|stage| stage.id == Id::Known(step));
        let mark = stage.and_then(|stage| self.plans[plan].runs[run].marks[stage].as_mut());
        let mark = mark.ok_or_else(|| vec!["Step completion not found"])?;
        mark.status = match action.to_lowercase().as_str() {
            "complete" => StepStatus::Completed,
            "skip" => StepStatus::Skipped,
            _ => return Err(vec!["Invalid action. Use 'complete' or 'skip'"]),
        };
        mark.at = Some(When::Now);
        let reply = RoutinesReply::Mark(mark.clone());
        Ok(self.done_pure(plan, reply, RoutineAction::StepCompleted))
    }

    fn add_step(
        &mut self,
        target: Target,
        text: &str,
        notes: Option<&String>,
        position: Option<i32>,
    ) -> Outcome {
        check_text_pure(text)?;
        check_notes_pure(notes)?;
        let plan = self.find_pure(target)?;
        if position.is_some_and(|position| position < 0) {
            return Err(vec![POSITION_NEGATIVE]);
        }
        let stages = &mut self.plans[plan].stages;
        let index = position.map_or(usize::MAX, |position| index_pure(position.max(1) - 1));
        let index = index.min(stages.len());
        let stage = Stage {
            id: Id::New,
            text: text.to_owned(),
            notes: notes.cloned(),
        };
        stages.insert(index, stage.clone());
        for run in &mut self.plans[plan].runs {
            run.marks.insert(index, None);
        }
        let reply = RoutinesReply::Step(stage, at_pure(index));
        Ok(self.done_pure(plan, reply, RoutineAction::RoutineUpdated))
    }

    fn stage_changed_pure(&self, plan: usize, step: usize) -> RoutinesSuccess {
        let stage = self.plans[plan].stages[step].clone();
        let reply = RoutinesReply::Step(stage, at_pure(step));
        self.done_pure(plan, reply, RoutineAction::RoutineUpdated)
    }

    fn move_step(&mut self, target: Target, id: i32, position: i32) -> Outcome {
        let (plan, step) = self.find_step_pure(target, id)?;
        if position < 0 {
            return Err(vec![POSITION_NEGATIVE]);
        }
        let goal = index_pure(position);
        if goal >= self.plans[plan].stages.len() {
            return Err(vec![POSITION_OUT_OF_RANGE]);
        }
        let stage = self.plans[plan].stages.remove(step);
        self.plans[plan].stages.insert(goal, stage);
        for run in &mut self.plans[plan].runs {
            let mark = run.marks.remove(step);
            run.marks.insert(goal, mark);
        }
        Ok(self.stage_changed_pure(plan, goal))
    }

    pub fn apply(&mut self, operation: &RoutinesOperation, today: NaiveDate) -> Outcome {
        if operation.is_read_pure() {
            return self.read_pure(operation, today);
        }
        match operation {
            RoutinesOperation::AddStep(target, text, notes, position) => {
                self.add_step(*target, text, notes.as_ref(), *position)
            }
            RoutinesOperation::EditStep(target, id, text) => {
                check_text_pure(text)?;
                let (plan, step) = self.find_step_pure(*target, *id)?;
                self.plans[plan].stages[step].text.clone_from(text);
                Ok(self.stage_changed_pure(plan, step))
            }
            RoutinesOperation::NoteStep(target, id, notes) => {
                check_notes_pure(notes.as_ref())?;
                let (plan, step) = self.find_step_pure(*target, *id)?;
                self.plans[plan].stages[step].notes.clone_from(notes);
                Ok(self.stage_changed_pure(plan, step))
            }
            RoutinesOperation::MoveStep(target, id, position) => {
                self.move_step(*target, *id, *position)
            }
            RoutinesOperation::DeleteStep(target, id) => {
                let (plan, step) = self.find_step_pure(*target, *id)?;
                self.plans[plan].stages.remove(step);
                for run in &mut self.plans[plan].runs {
                    run.marks.remove(step);
                }
                Ok(self.done_pure(plan, RoutinesReply::Nothing, RoutineAction::RoutineUpdated))
            }
            _ => self.apply_to_plan(operation, today),
        }
    }
}

pub fn stage_pure(step: &Step) -> Stage {
    Stage {
        id: Id::Known(step.id.expect("stored steps have ids")),
        text: step.text.clone(),
        notes: step.notes.clone(),
    }
}

pub fn mark_pure(completion: &StepCompletion) -> Mark {
    Mark {
        id: Id::Known(completion.id.expect("stored completions have ids")),
        status: completion.status,
        at: completion.completed_at.map(When::Known),
    }
}

pub fn run_pure(execution: &Execution, marks: Vec<Option<Mark>>) -> Run {
    Run {
        id: Id::Known(execution.id.expect("stored executions have ids")),
        date: execution.date,
        started: When::Known(execution.started_at),
        ended: execution.completed_at.map(When::Known),
        status: execution.status,
        marks,
    }
}

fn plan_pure(tables: &RoutinesTables, routine: &Routine) -> Plan {
    let mut steps: Vec<&Step> = tables
        .steps
        .values()
        .filter(|step| step.routine_id == routine.id)
        .collect();
    steps.sort_by_key(|step| step.position);
    let executions = tables
        .executions
        .values()
        .filter(|item| item.routine_id == routine.id);
    let runs = executions.map(|execution| {
        let mark = |step: &&Step| {
            let mut completions = tables.completions.values();
            let completion = completions.find(|item| {
                Some(item.execution_id) == execution.id && Some(item.step_id) == step.id
            });
            completion.map(mark_pure)
        };
        run_pure(execution, steps.iter().map(mark).collect())
    });
    let schedules = tables
        .schedules
        .values()
        .filter(|item| item.routine_id == routine.id);
    let dismissals = tables.dismissals.iter().filter(|(id, _)| *id == routine.id);
    Plan {
        id: Id::Known(routine.id),
        name: routine.name.clone(),
        runs: runs.collect(),
        stages: steps.into_iter().map(stage_pure).collect(),
        schedule: schedules
            .map(|item| (item.day_of_week, item.prompt_time))
            .collect(),
        dismissed: dismissals.map(|(_, day)| *day).collect(),
    }
}

pub fn state_pure(tables: &RoutinesTables, user_id: i32) -> RoutinesState {
    let owned = tables
        .routines
        .values()
        .filter(|routine| routine.user_id == user_id);
    RoutinesState {
        version: tables.versions.get(&user_id).copied().unwrap_or(0),
        plans: owned.map(|routine| plan_pure(tables, routine)).collect(),
    }
}
