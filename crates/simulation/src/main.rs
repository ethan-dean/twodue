mod clients;
mod cluster;
mod engine;
mod models;
mod options;
mod run;
mod seeds;
mod stores;

use foundation::ports::Clock;
use foundation::real::SystemClock;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::options::{Options, options_pure};
use crate::run::{Summary, run_seed};
use crate::seeds::FIXED_BUG_SEEDS;

const SEEDS_RUN_TWICE: u64 = 50;

thread_local! {
    static SEED: Cell<u64> = const { Cell::new(0) };
}

fn install_panic_message() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |details| {
        print(details);
        let seed = SEED.get();
        eprintln!("seed {seed} failed, replay it with: cargo run -p simulation -- replay {seed}");
    }));
}

fn run(seed: u64) -> Summary {
    SEED.set(seed);
    run_seed(seed, false)
}

fn run_all(seeds: &[u64]) -> (u64, BTreeMap<String, u64>) {
    let next = AtomicU64::new(0);
    let totals = Mutex::new((0_u64, BTreeMap::<String, u64>::new()));
    let workers = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(seed) = usize::try_from(index).ok().and_then(|at| seeds.get(at))
                    else {
                        break;
                    };
                    let summary = run(*seed);
                    if index < SEEDS_RUN_TWICE {
                        assert!(
                            run(*seed).trace == summary.trace,
                            "two runs of a seed differ"
                        );
                    }
                    let mut totals = totals.lock().expect("a panic ends the process");
                    totals.0 += summary.steps;
                    for (name, count) in summary.counts {
                        *totals.1.entry(name).or_insert(0) += count;
                    }
                }
            });
        }
    });
    totals.into_inner().expect("a panic ends the process")
}

fn replay(seed: u64) {
    SEED.set(seed);
    let summary = run_seed(seed, true);
    println!("seed {seed} passed, trace {:016x}", summary.trace);
}

fn main() {
    install_panic_message();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let start = SystemClock.now();
    let clock_seed = u64::try_from(start.timestamp_micros()).expect("the clock is set");
    let options = match options_pure(&arguments, clock_seed) {
        Ok(options) => options,
        Err(usage) => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    let (first, count, is_counted) = match options {
        Options::Replay(seed) => return replay(seed),
        Options::Run {
            first,
            count,
            is_counted,
        } => (first, count, is_counted),
    };
    let mut seeds = FIXED_BUG_SEEDS.to_vec();
    let fixed = seeds.len();
    seeds.extend(first..first + count);
    println!("simulating {fixed} stored seeds and {count} seeds from {first}");
    let (steps, counts) = run_all(&seeds);
    if is_counted {
        for (name, count) in &counts {
            println!("{count:>9} {name}");
        }
    }
    let seconds = (SystemClock.now() - start).num_milliseconds() / 1000;
    println!(
        "simulation passed: {} seeds, {steps} steps, {seconds} s",
        seeds.len()
    );
}
