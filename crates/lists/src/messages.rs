use foundation::text::TextRule;

pub const LIST_NOT_FOUND: &str = "List not found";
pub const LIST_NOT_OWNED: &str = "Unauthorized access to list";
pub const LIST_NAME_TAKEN: &str = "A list with this name already exists";
pub const ITEM_NOT_FOUND: &str = "Todo not found";
pub const ITEM_NOT_IN_LIST: &str = "Todo does not belong to this list";
pub const LIST_DELETED: &str = "List deleted successfully";
pub const ITEM_DELETED: &str = "Todo deleted successfully";

pub const LIST_NAME: TextRule = TextRule {
    required: "List name is required",
    too_long: "List name must be at most 100 characters",
    characters_max: 100,
};

pub const REJECTIONS: &[&str] = &[
    LIST_NOT_FOUND,
    LIST_NOT_OWNED,
    LIST_NAME_TAKEN,
    ITEM_NOT_FOUND,
    ITEM_NOT_IN_LIST,
    LIST_NAME.required,
    LIST_NAME.too_long,
    foundation::text::ITEM_TEXT.required,
    foundation::text::ITEM_TEXT.too_long,
    foundation::ordering::POSITION_NEGATIVE,
    foundation::ordering::POSITION_OUT_OF_RANGE,
];
