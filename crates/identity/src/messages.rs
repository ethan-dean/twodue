pub const EMAIL_REQUIRED: &str = "Email is required";
pub const EMAIL_INVALID: &str = "Email must be valid";
pub const EMAIL_TAKEN: &str = "Email already exists";
pub const PASSWORD_REQUIRED: &str = "Password is required";
pub const PASSWORD_TOO_SHORT: &str = "Password must be at least 8 characters long";
pub const PASSWORD_UPPERCASE: &str = "Password must contain at least one uppercase letter";
pub const PASSWORD_DIGIT: &str = "Password must contain at least one number";
pub const PASSWORD_SPECIAL: &str = "Password must contain at least one special character";
pub const TIMEZONE_INVALID: &str = "Invalid timezone";
pub const CREDENTIALS_INVALID: &str = "Invalid email or password";
pub const EMAIL_NOT_VERIFIED: &str =
    "Email not verified. Please check your inbox for verification email.";
pub const TOKEN_REQUIRED: &str = "Token is required";
pub const NEW_PASSWORD_REQUIRED: &str = "New password is required";
pub const RESET_TOKEN_INVALID: &str = "Invalid or expired token";
pub const RESET_TOKEN_EXPIRED: &str = "Token has expired";
pub const VERIFICATION_TOKEN_INVALID: &str = "This verification link is invalid or has already \
     been used. If you already verified your email, you can login now.";
pub const VERIFICATION_TOKEN_EXPIRED: &str = "Verification token has expired";
pub const EMAIL_ALREADY_VERIFIED: &str = "Your email is already verified. You can login now.";
pub const USER_NOT_FOUND: &str = "User not found";
pub const ACCENT_COLOR_INVALID: &str =
    "Invalid accent color format. Must be a hex color like #4CAF50";
pub const EMAIL_REJECTED: &str = "Failed to send email: the address was not accepted";
pub const EMAIL_UNAVAILABLE: &str = "Failed to send email: the email service is unavailable";
pub const IMPORT_TOO_LARGE: &str = "Import must be at most 10 MB";
pub const IMPORT_TOO_MANY: &str = "Import must be at most 100000 records";

pub const REGISTERED: &str =
    "Registration successful. Please check your email to verify your account.";
pub const RESET_REQUESTED: &str = "Password reset token generated";
pub const PASSWORD_RESET: &str = "Password reset successful";
pub const EMAIL_VERIFIED: &str = "Email verified successfully";
pub const IMPORTED: &str = "Import completed successfully";
pub const NO_WORKSPACES: &str = "No workspaces found in TeuxDeux export";
pub const NOT_AN_OBJECT: &str = "the file is not a JSON object";

pub const REJECTIONS: &[&str] = &[
    EMAIL_REQUIRED,
    EMAIL_INVALID,
    EMAIL_TAKEN,
    PASSWORD_REQUIRED,
    PASSWORD_TOO_SHORT,
    PASSWORD_UPPERCASE,
    PASSWORD_DIGIT,
    PASSWORD_SPECIAL,
    TIMEZONE_INVALID,
    CREDENTIALS_INVALID,
    EMAIL_NOT_VERIFIED,
    TOKEN_REQUIRED,
    NEW_PASSWORD_REQUIRED,
    RESET_TOKEN_INVALID,
    RESET_TOKEN_EXPIRED,
    VERIFICATION_TOKEN_INVALID,
    VERIFICATION_TOKEN_EXPIRED,
    EMAIL_ALREADY_VERIFIED,
    USER_NOT_FOUND,
    ACCENT_COLOR_INVALID,
    EMAIL_REJECTED,
    EMAIL_UNAVAILABLE,
    IMPORT_TOO_LARGE,
    IMPORT_TOO_MANY,
];
