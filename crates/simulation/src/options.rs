const DEFAULT_FIRST: u64 = 1;
const DEFAULT_COUNT: u64 = 3000;
const USAGE: &str = "usage: simulation [run COUNT | new COUNT | from FIRST COUNT | \
     coverage COUNT | replay SEED]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Options {
    Replay(u64),
    Run {
        first: u64,
        count: u64,
        is_counted: bool,
    },
}

pub fn options_pure(arguments: &[String], clock_seed: u64) -> Result<Options, &'static str> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let number = |text: &str| text.parse::<u64>().map_err(|_| USAGE);
    let run = |first, count| Options::Run {
        first,
        count,
        is_counted: false,
    };
    match words.as_slice() {
        [] => Ok(run(DEFAULT_FIRST, DEFAULT_COUNT)),
        ["run", count] => Ok(run(DEFAULT_FIRST, number(count)?)),
        ["new", count] => Ok(run(clock_seed, number(count)?)),
        ["from", first, count] => Ok(run(number(first)?, number(count)?)),
        ["coverage", count] => Ok(Options::Run {
            first: DEFAULT_FIRST,
            count: number(count)?,
            is_counted: true,
        }),
        ["replay", seed] => Ok(Options::Replay(number(seed)?)),
        _ => Err(USAGE),
    }
}
