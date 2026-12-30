use std::path::Path;
use std::process::Command;

use crate::comments::{comment_lines_pure, syntax_pure};
use crate::swift::swift_problems_pure;

pub const COLUMNS_MAX: usize = 100;

struct Problem {
    path: String,
    line: u32,
    text: &'static str,
}

const FORBIDDEN_IN_RUST: &[(&str, &str)] = &[
    (concat!("#[", "test]"), "unit tests are not allowed"),
    (concat!("cfg(", "test)"), "unit tests are not allowed"),
    (concat!("tokio::", "test"), "unit tests are not allowed"),
    (
        concat!("sqlx::query", "(\""),
        "SQL must be a named constant listed in STATEMENTS",
    ),
    (
        concat!("sqlx::query_scalar", "(\""),
        "SQL must be a named constant listed in STATEMENTS",
    ),
];

pub fn run(root: &Path) -> bool {
    let formatted = succeeds(root, "cargo", &["fmt", "--all", "--check"]);
    let linted = succeeds(
        root,
        "cargo",
        &["clippy", "--workspace", "--all-targets", "--quiet"],
    );
    let mut problems = Vec::new();
    for path in repository_files(root) {
        let Ok(source) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        problems.extend(file_problems_pure(&path, &source));
    }
    for problem in &problems {
        eprintln!("{}:{}: {}", problem.path, problem.line, problem.text);
    }
    let composed = succeeds(root, "node", &["router/compose.mjs", "--check"]);
    let web = succeeds(
        root,
        "npm",
        &["run", "--silent", "check", "--prefix", "web"],
    );
    formatted && linted && composed && web && problems.is_empty()
}

pub fn succeeds(root: &Path, program: &str, arguments: &[&str]) -> bool {
    let status = Command::new(program)
        .args(arguments)
        .current_dir(root)
        .status();
    let success = status.is_ok_and(|status| status.success());
    if !success {
        eprintln!("failed: {program} {}", arguments.join(" "));
    }
    success
}

fn repository_files(root: &Path) -> Vec<String> {
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root)
        .output()
        .expect("git lists files");
    assert!(output.status.success());
    let listing = String::from_utf8(output.stdout).expect("paths are UTF-8");
    listing.lines().map(str::to_owned).collect()
}

fn file_problems_pure(path: &str, source: &str) -> Vec<Problem> {
    let problem = |line, text| Problem {
        path: path.to_owned(),
        line,
        text,
    };
    let mut problems = Vec::new();
    if path.contains(".skills/") || path.contains(".github/") {
        problems.push(problem(1, "skills folders and CI are not allowed"));
    }
    match syntax_pure(path) {
        None => problems.push(problem(1, "the comment check does not know this file type")),
        Some(syntax) => {
            let mut lines = comment_lines_pure(source, syntax);
            if path.ends_with("Package.swift") && source.starts_with("// swift-tools-version:") {
                lines.retain(|line| *line != 1);
            }
            problems.extend(lines.into_iter().map(|line| problem(line, "comment")));
        }
    }
    if path.ends_with(".rs") {
        problems.extend(
            rust_problems_pure(source)
                .into_iter()
                .map(|(at, text)| problem(at, text)),
        );
    }
    if path.ends_with(".swift") {
        problems.extend(
            swift_problems_pure(path, source)
                .into_iter()
                .map(|(at, text)| problem(at, text)),
        );
    }
    problems
}

fn rust_problems_pure(source: &str) -> Vec<(u32, &'static str)> {
    let mut problems = Vec::new();
    for (line, number) in source.lines().zip(1u32..) {
        if line.chars().count() > COLUMNS_MAX {
            problems.push((number, "line is longer than 100 columns"));
        }
        if breaks_purity_pure(line) {
            problems.push((number, "a pure function cannot be async"));
        }
        for (pattern, text) in FORBIDDEN_IN_RUST {
            if line.contains(pattern) {
                problems.push((number, text));
            }
        }
    }
    problems
}

fn breaks_purity_pure(line: &str) -> bool {
    let Some((_, signature)) = line.split_once(concat!("async", " fn ")) else {
        return false;
    };
    signature
        .split('(')
        .next()
        .is_some_and(|name| name.ends_with("_pure"))
}
