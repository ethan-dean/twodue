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
        return Err(Fault::rejected(rule.required));
    }
    if is_too_long_pure(text, rule.characters_max) {
        return Err(Fault::rejected(rule.too_long));
    }
    Ok(())
}
