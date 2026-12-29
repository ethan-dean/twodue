pub const TODO_NOT_FOUND: &str = "Todo not found";
pub const TODO_NOT_OWNED: &str = "Unauthorized access to todo";
pub const RECURRING_NOT_FOUND: &str = "Recurring todo not found";
pub const RECURRING_NOT_OWNED: &str = "Unauthorized access";
pub const DATES_REQUIRED: &str = "Either date or both startDate and endDate are required";
pub const DATES_REVERSED: &str = "End date must not be before start date";
pub const DATES_TOO_FAR_APART: &str = "Date range must be at most 62 days";
pub const TODO_DELETED: &str = "Todo deleted successfully";
pub const VIRTUAL_TODO_DELETED: &str = "Virtual todo deleted successfully";

pub const REJECTIONS: &[&str] = &[
    TODO_NOT_FOUND,
    TODO_NOT_OWNED,
    RECURRING_NOT_FOUND,
    RECURRING_NOT_OWNED,
    DATES_REQUIRED,
    DATES_REVERSED,
    DATES_TOO_FAR_APART,
    foundation::text::ITEM_TEXT.required,
    foundation::text::ITEM_TEXT.too_long,
    foundation::ordering::POSITION_NEGATIVE,
    foundation::ordering::POSITION_OUT_OF_RANGE,
];
