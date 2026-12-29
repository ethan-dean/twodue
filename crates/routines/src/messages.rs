use foundation::text::TextRule;

pub const ROUTINE_NOT_FOUND: &str = "Routine not found";
pub const ROUTINE_NOT_OWNED: &str = "Unauthorized access to routine";
pub const ROUTINE_NAME_TAKEN: &str = "A routine with this name already exists";
pub const STEP_NOT_FOUND: &str = "Step not found";
pub const STEP_NOT_IN_ROUTINE: &str = "Step does not belong to this routine";
pub const EXECUTION_NOT_FOUND: &str = "Completion not found";
pub const EXECUTION_NOT_OWNED: &str = "Unauthorized access to completion";
pub const EXECUTION_FINISHED: &str = "Routine is already finished";
pub const EXECUTION_LOCKED: &str = "Cannot modify a finished routine execution";
pub const COMPLETED_TODAY: &str = "Routine already completed today";
pub const STEP_COMPLETION_NOT_FOUND: &str = "Step completion not found";
pub const ACTION_REQUIRED: &str = "Action is required";
pub const ACTION_INVALID: &str = "Invalid action. Use 'complete' or 'skip'";
pub const DAY_INVALID: &str = "Day of week must be between 0 (Sunday) and 6 (Saturday)";
pub const DAY_REPEATED: &str = "Day of week must not repeat";
pub const NOTES_TOO_LONG: &str = "Notes must be at most 10000 characters";
pub const DATES_REVERSED: &str = "End date must not be before start date";
pub const DATES_TOO_FAR_APART: &str = "Date range must be at most 366 days";
pub const ROUTINE_DELETED: &str = "Routine deleted successfully";
pub const STEP_DELETED: &str = "Step deleted successfully";
pub const PROMPT_DISMISSED: &str = "Prompt dismissed";

pub const NOTES_CHARACTERS_MAX: u32 = 10_000;

pub const ROUTINE_NAME: TextRule = TextRule {
    required: "Name is required",
    too_long: "Name must be at most 255 characters",
    characters_max: 255,
};

pub const REJECTIONS: &[&str] = &[
    ROUTINE_NOT_FOUND,
    ROUTINE_NOT_OWNED,
    ROUTINE_NAME_TAKEN,
    STEP_NOT_FOUND,
    STEP_NOT_IN_ROUTINE,
    EXECUTION_NOT_FOUND,
    EXECUTION_NOT_OWNED,
    EXECUTION_FINISHED,
    EXECUTION_LOCKED,
    COMPLETED_TODAY,
    STEP_COMPLETION_NOT_FOUND,
    ACTION_REQUIRED,
    ACTION_INVALID,
    DAY_INVALID,
    DAY_REPEATED,
    NOTES_TOO_LONG,
    DATES_REVERSED,
    DATES_TOO_FAR_APART,
    ROUTINE_NAME.required,
    ROUTINE_NAME.too_long,
    foundation::text::ITEM_TEXT.required,
    foundation::text::ITEM_TEXT.too_long,
    foundation::ordering::POSITION_NEGATIVE,
    foundation::ordering::POSITION_OUT_OF_RANGE,
];
