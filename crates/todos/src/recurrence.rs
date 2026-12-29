use chrono::{Datelike, NaiveDate};

use crate::model::{RecurrenceType, Recurring};

const PHRASES: [(&[&str], RecurrenceType); 5] = [
    (&["every", "day"], RecurrenceType::Daily),
    (&["every", "week"], RecurrenceType::Weekly),
    (&["every", "other", "week"], RecurrenceType::Biweekly),
    (&["every", "month"], RecurrenceType::Monthly),
    (&["every", "year"], RecurrenceType::Yearly),
];

pub fn parse_phrase_pure(text: &str) -> Option<(RecurrenceType, String)> {
    PHRASES.iter().find_map(|(words, recurrence)| {
        let rest = strip_phrase_pure(text, words)?;
        Some((*recurrence, rest.to_owned()))
    })
}

fn strip_phrase_pure<'text>(text: &'text str, words: &[&str]) -> Option<&'text str> {
    assert!(!words.is_empty());
    let mut rest = text.trim_end();
    for word in words.iter().rev() {
        let start = rest.len().checked_sub(word.len())?;
        let tail = rest.get(start..)?;
        if !tail.eq_ignore_ascii_case(word) {
            return None;
        }
        let before = &rest[..start];
        if !before.ends_with(char::is_whitespace) {
            return None;
        }
        rest = before.trim_end();
    }
    Some(rest.trim_start())
}

pub fn occurs_pure(recurrence: RecurrenceType, start: NaiveDate, target: NaiveDate) -> bool {
    if target < start {
        return false;
    }
    let days = target.signed_duration_since(start).num_days();
    assert!(days >= 0);
    match recurrence {
        RecurrenceType::Daily => true,
        RecurrenceType::Weekly => days % 7 == 0,
        RecurrenceType::Biweekly => days % 14 == 0,
        RecurrenceType::Monthly => {
            target.day()
                == start
                    .day()
                    .min(month_length_pure(target.year(), target.month()))
        }
        RecurrenceType::Yearly => {
            target.month() == start.month()
                && target.day()
                    == start
                        .day()
                        .min(month_length_pure(target.year(), target.month()))
        }
    }
}

pub const fn month_length_pure(year: i32, month: u32) -> u32 {
    assert!(month >= 1);
    assert!(month <= 12);
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

pub fn is_due_pure(recurring: &Recurring, date: NaiveDate) -> bool {
    recurring.end_date.is_none_or(|end_date| end_date >= date)
        && occurs_pure(recurring.recurrence, recurring.start_date, date)
}
