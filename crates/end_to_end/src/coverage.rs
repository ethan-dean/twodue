use std::collections::BTreeSet;
use workbench::environment::SERVICES;

use crate::api::Api;

const REQUIRED_BY_SCHEMA: &str = "the schema marks the argument as required";
const CHECKED_DIRECTLY: &str = "it is an email field, checked by the registration scenario";
const PARTIAL: &str = "a prefix of messages that are checked in full";
const LOOKED_UP: &str = "the row is locked and present by then, so a missing one is reported \
     by the ownership checks";

pub const UNREACHABLE: &[(&str, &str)] = &[
    ("Position is required", REQUIRED_BY_SCHEMA),
    ("Assigned date is required", REQUIRED_BY_SCHEMA),
    ("Target date is required", REQUIRED_BY_SCHEMA),
    ("Recurring todo ID is required", REQUIRED_BY_SCHEMA),
    ("Instance date is required", REQUIRED_BY_SCHEMA),
    ("Day of week is required", REQUIRED_BY_SCHEMA),
    ("Todo not found in list", LOOKED_UP),
    ("Step not found in routine", LOOKED_UP),
    ("Failed to send email: …", PARTIAL),
    ("Verify your ToDue email address", CHECKED_DIRECTLY),
    ("Reset your ToDue password", CHECKED_DIRECTLY),
    ("ToDue <noreply@ethandean.dev>", CHECKED_DIRECTLY),
    ("Authorization: Bearer <token>", "it is a header"),
];

fn contract_messages_pure(source: &str) -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    for line in source.lines() {
        for text in line.split('`').skip(1).step_by(2) {
            let is_sentence = text.starts_with(|letter: char| letter.is_ascii_uppercase())
                && text.contains(' ')
                && !text.contains("/api/");
            if is_sentence {
                messages.insert(text.to_owned());
            }
        }
    }
    messages
}

fn promised_messages(api: &Api) -> BTreeSet<String> {
    let mut messages = BTreeSet::new();
    for name in ["conventions", "identity", "todos", "lists", "routines"] {
        let path = api.environment.root.join(format!("docs/api/{name}.md"));
        let source = std::fs::read_to_string(path).expect("the contract is readable");
        messages.extend(contract_messages_pure(&source));
    }
    let produced = [
        identity::messages::REJECTIONS,
        todos::messages::REJECTIONS,
        lists::messages::REJECTIONS,
        routines::messages::REJECTIONS,
    ];
    messages.extend(
        produced
            .into_iter()
            .flatten()
            .map(|text| (*text).to_owned()),
    );
    messages.extend([
        foundation::fault::CONFLICT_MESSAGE.to_owned(),
        foundation::fault::INTERNAL_MESSAGE.to_owned(),
        foundation::fault::UNAUTHENTICATED_MESSAGE.to_owned(),
    ]);
    messages
}

fn missing_statements(api: &Api) -> Vec<String> {
    let log = std::fs::read_to_string(api.environment.log_path_pure("postgres"));
    let log = log.expect("the database log is readable");
    let statements = [
        foundation::postgres::STATEMENTS,
        identity::postgres::STATEMENTS,
        todos::postgres::STATEMENTS,
        lists::postgres::STATEMENTS,
        routines::postgres::STATEMENTS,
    ];
    assert!(statements.len() == SERVICES.len() + 1);
    let missing = statements
        .into_iter()
        .flatten()
        .filter(|statement| !log.contains(**statement));
    missing.map(|statement| (*statement).to_owned()).collect()
}

pub fn missing(api: &Api) -> Vec<String> {
    let mut problems = Vec::new();
    let seen = api.seen.lock().expect("a panic ends the process");
    for operation in api.schema.operation_names_pure() {
        if !seen.operations.contains(&operation) {
            problems.push(format!("operation never called: {operation}"));
        }
    }
    for message in promised_messages(api) {
        let excuse = UNREACHABLE.iter().find(|(text, _)| *text == message);
        match (excuse, seen.messages.contains(&message)) {
            (None, false) => problems.push(format!("message never produced: {message}")),
            (Some(_), true) => problems.push(format!("message is reachable: {message}")),
            _ => {}
        }
    }
    let statements = missing_statements(api).into_iter();
    problems.extend(statements.map(|text| format!("SQL never run: {text}")));
    problems
}
