use crate::check::COLUMNS_MAX;

const FUNCTION_LINES_MAX: u32 = 70;

const EFFECT_FILES: &[&str] = &["RealTimeSource.swift", "TestEffects.swift"];

const EFFECTS: &[&str] = &[
    "Date()",
    "Date.now",
    "Task.sleep",
    ".random(",
    ".randomElement(",
    "UUID()",
    "ContinuousClock",
    "asyncAfter",
    "Timer.",
];

struct OpenFunction {
    line: u32,
    indentation: usize,
}

pub fn swift_problems_pure(path: &str, source: &str) -> Vec<(u32, &'static str)> {
    let has_effects = EFFECT_FILES.iter().any(|name| path.ends_with(name));
    let mut open: Vec<OpenFunction> = Vec::new();
    let mut problems = Vec::new();
    for (line, number) in source.lines().zip(1u32..) {
        if line.chars().count() > COLUMNS_MAX {
            problems.push((number, "line is longer than 100 columns"));
        }
        if !has_effects && EFFECTS.iter().any(|effect| line.contains(effect)) {
            problems.push((number, "clocks, sleeps and randomness have one file"));
        }
        if line.contains("Pure(") && line.contains("func ") && line.contains(" async ") {
            problems.push((number, "a pure function cannot be async"));
        }
        let indentation = line.len() - line.trim_start().len();
        if line.trim_start().starts_with('}') {
            for function in open.extract_if(.., |function| function.indentation >= indentation) {
                let is_long = number - function.line >= FUNCTION_LINES_MAX;
                if is_long && function.indentation == indentation {
                    problems.push((function.line, "function is longer than 70 lines"));
                }
            }
        }
        if starts_function_pure(line) && !line.ends_with('}') {
            open.push(OpenFunction {
                line: number,
                indentation,
            });
        }
    }
    problems
}

fn starts_function_pure(line: &str) -> bool {
    let words = line.trim_start();
    words.starts_with("init(")
        || words.contains(" init(") && words.ends_with(['{', '('])
        || words.starts_with("func ")
        || words.contains(" func ")
        || words.contains("var ") && words.ends_with("View {")
}
