use std::collections::{BTreeMap, BTreeSet};

use crate::fault::Fault;

#[derive(Clone, Copy, Debug)]
pub struct TextRule {
    pub required: &'static str,
    pub too_long: &'static str,
    pub characters_max: u32,
}

pub const ITEM_TEXT: TextRule = TextRule {
    required: "Text is required",
    too_long: "Text must be at most 500 characters",
    characters_max: 500,
};

pub fn is_blank_pure(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

pub fn is_too_long_pure(text: &str, characters_max: u32) -> bool {
    assert!(characters_max > 0);
    let characters_max = usize::try_from(characters_max).expect("limit fits in usize");
    text.chars().nth(characters_max).is_some()
}

pub fn check_text_pure(text: &str, rule: TextRule) -> Result<(), Fault> {
    if is_blank_pure(text) || text.contains('\0') {
        return Err(Fault::rejected_pure(rule.required));
    }
    if is_too_long_pure(text, rule.characters_max) {
        return Err(Fault::rejected_pure(rule.too_long));
    }
    Ok(())
}

pub fn unique_names_pure(
    names: &[&str],
    mut taken: BTreeSet<String>,
    characters_max: u32,
) -> Vec<String> {
    let attempts_max = names.len() + taken.len() + 1;
    let mut numbers: BTreeMap<&str, u32> = BTreeMap::new();
    let mut unique = Vec::with_capacity(names.len());
    for name in names {
        let number = numbers.entry(name).or_insert(0);
        let mut candidate = numbered_name_pure(name, *number, characters_max);
        for _ in 0..attempts_max {
            if !taken.contains(&candidate) {
                break;
            }
            *number += 1;
            candidate = numbered_name_pure(name, *number, characters_max);
        }
        assert!(taken.insert(candidate.clone()));
        unique.push(candidate);
    }
    assert!(unique.len() == names.len());
    unique
}

fn numbered_name_pure(name: &str, number: u32, characters_max: u32) -> String {
    if number == 0 {
        return name.to_owned();
    }
    let suffix = format!(" ({number})");
    let characters_max = usize::try_from(characters_max).expect("limit fits in usize");
    assert!(suffix.len() < characters_max);
    let kept: String = name.chars().take(characters_max - suffix.len()).collect();
    kept + &suffix
}
