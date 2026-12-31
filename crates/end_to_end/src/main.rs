#![allow(clippy::disallowed_methods)]

mod api;
mod build;
mod coverage;
mod listener;
mod scenarios;
mod schema;

use futures::future::BoxFuture;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinSet;
use workbench::environment::{Environment, repository_root};

use crate::api::{Api, now};
use crate::scenarios::{
    access, changes, disruption, identity, limits, lists, load, routines, todos, transfer, versions,
};

const USAGE: &str = "usage: end_to_end | end_to_end run COUNT | only TEXT | gate";
const PORT_BASE: u16 = 4200;
const RUNS_MAX: u32 = 100;
const SCENARIO_TIMEOUT: Duration = Duration::from_secs(300);
const SETTLE_DELAY: Duration = Duration::from_secs(5);

type Scenario = (&'static str, fn(Arc<Api>) -> BoxFuture<'static, ()>);

macro_rules! scenarios {
    ($($module:ident :: $name:ident),* $(,)?) => {
        &[$((
            concat!(stringify!($module), "::", stringify!($name)),
            |api| Box::pin($module::$name(api)),
        )),*]
    };
}

const TOGETHER: &[Scenario] = scenarios![
    identity::registration,
    identity::aged_links,
    identity::password_reset,
    identity::profile,
    identity::simultaneous_registration,
    identity::timezone_reaches_services,
    todos::plain_todos,
    todos::recurring_todos,
    todos::text_starts_recurrence,
    todos::recurrence_dates,
    todos::rollover,
    todos::simultaneous_instances,
    todos::refusals,
    lists::lists,
    lists::refusals,
    routines::routine_setup,
    routines::executions,
    routines::prompts,
    routines::refusals,
    access::isolation,
    access::anonymous,
    access::tokens,
    access::only_listed_operations,
    changes::monthly_and_yearly_include_their_start,
    changes::past_recurring_todo_starts_on_its_date,
    changes::moved_todo_goes_after_the_unfinished,
    changes::streaks_count_each_date_once,
    changes::step_positions_stay_contiguous,
    changes::invalid_input_names_the_problem,
    changes::unknown_timezones_are_rejected,
    changes::reset_requests_always_succeed,
    changes::inputs_are_bounded,
    transfer::todue_round_trip,
    transfer::bad_records,
    transfer::teuxdeux,
    transfer::import_bounds,
    versions::wrong_versions,
    versions::refused_edits_keep_the_version,
    versions::simultaneous_edits,
    versions::two_devices,
    versions::import_with_a_device_open,
    limits::schemas,
    limits::health,
    limits::subscription_limit,
    limits::stuck_at_service,
    limits::stuck_at_router,
    limits::second_instance,
    limits::deleted_account,
];

const ALONE: &[Scenario] = scenarios![
    limits::outbox_empties,
    load::account_timing,
    load::hashing_load,
    load::many_users,
    load::large_import,
    disruption::lock_conflict,
    disruption::graceful_shutdown,
    disruption::failed_import,
    disruption::mail_outage,
    disruption::login_without_todos,
    disruption::cold_timezones,
    disruption::service_restarts,
    disruption::broker_restarts,
    disruption::broker_loses_everything,
    disruption::database_restarts,
    limits::outbox_empties,
    disruption::debug_logging,
];

async fn run_scenario(api: Arc<Api>, (name, scenario): Scenario) {
    let started = now();
    let finished = tokio::time::timeout(SCENARIO_TIMEOUT, scenario(api)).await;
    assert!(finished.is_ok(), "{name} did not finish");
    let elapsed = (now() - started).to_std().unwrap_or_default();
    println!("passed {name} in {:.1} s", elapsed.as_secs_f64());
}

fn chosen_pure(scenarios: &[Scenario], filter: &str) -> Vec<Scenario> {
    let names = scenarios.iter().copied();
    names.filter(|(name, _)| name.contains(filter)).collect()
}

async fn run_once(filter: &str) -> Result<(), String> {
    let root = repository_root();
    let directory = root.join(".local/end_to_end");
    let mut environment = Environment::new(&root, &directory, PORT_BASE);
    environment.log_statements = true;
    environment.clear();
    environment.start().await?;
    let api = Api::new(environment);
    tokio::time::sleep(SETTLE_DELAY).await;
    load::report_memory(&api, "idle");
    let mut together = JoinSet::new();
    for scenario in chosen_pure(TOGETHER, filter) {
        together.spawn(run_scenario(Arc::clone(&api), scenario));
    }
    while let Some(finished) = together.join_next().await {
        finished.map_err(|error| error.to_string())?;
    }
    for scenario in chosen_pure(ALONE, filter) {
        run_scenario(Arc::clone(&api), scenario).await;
    }
    let missing = if filter.is_empty() {
        coverage::missing(&api)
    } else {
        Vec::new()
    };
    api.environment.stop();
    if missing.is_empty() {
        return Ok(());
    }
    Err(missing.join("\n"))
}

async fn run(count: u32, filter: &str) -> Result<(), String> {
    let root = repository_root();
    let identifier = build::identifier(&root);
    for index in 1..=count {
        println!("run {index} of {count}, build {identifier}");
        run_once(filter).await?;
        assert!(build::identifier(&root) == identifier);
        println!("end to end run {index} passed");
    }
    if filter.is_empty() {
        build::record_pass(&root, &identifier, count);
    }
    Ok(())
}

fn gate() -> Result<(), String> {
    let root = repository_root();
    let identifier = build::identifier(&root);
    if build::has_passed(&root, &identifier) {
        println!("build {identifier} has passed");
        return Ok(());
    }
    Err(format!(
        "build {identifier} has not passed its end to end run"
    ))
}

fn stop_everything_on_panic() {
    let print = std::panic::take_hook();
    let first = std::sync::Mutex::new(());
    std::panic::set_hook(Box::new(move |details| {
        let _only_one = first.lock();
        print(details);
        let root = repository_root();
        Environment::new(&root, &root.join(".local/end_to_end"), PORT_BASE).stop();
        std::process::exit(1);
    }));
}

#[tokio::main]
async fn main() -> ExitCode {
    stop_everything_on_panic();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        [] => run(1, "").await,
        ["run", count] => match count.parse() {
            Ok(count) if (1..=RUNS_MAX).contains(&count) => run(count, "").await,
            _ => Err(USAGE.to_owned()),
        },
        ["only", filter] => run(1, filter).await,
        ["gate"] => gate(),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
