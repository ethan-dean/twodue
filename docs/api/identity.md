# identity

## Operations
None of these emit events.

| REST | GraphQL | Errors |
|---|---|---|
| `POST /api/auth/register` | `register` | `Email already exists`, `Invalid timezone`, password rules, `Failed to send email: …` |
| `POST /api/auth/login` | `login` | `Invalid email or password`, `Email not verified. Please check your inbox for verification email.` |
| `POST /api/auth/reset-password-request` | `requestPasswordReset` | |
| `POST /api/auth/reset-password` | `resetPassword` | `Invalid or expired token`, `Token has expired`, password rules |
| `GET /api/auth/verify-email` | `verifyEmail` | `This verification link is invalid or has already been used. If you already verified your email, you can login now.`, `Verification token has expired`, `Your email is already verified. You can login now.` |
| `GET /api/user/me` | `me` | `User not found` |
| `GET /api/user/current-date` | `currentDate` | |
| `GET /api/user/timezones` | `timezones` | |
| `PUT /api/user/timezone` | `updateTimezone` | `Invalid timezone` |
| `PUT /api/user/accent-color` | `updateAccentColor` | `Invalid accent color format. Must be a hex color like #4CAF50` |
| `GET /api/user/export` | `exportData` | |
| `POST /api/user/import` | `importData` | failures are `success: false` with a message, not errors |

## Behaviour
- Password, checked in this order: present (`Password is required`), at least 8 characters (`Password must be at least 8 characters long`), an uppercase letter (`Password must contain at least one uppercase letter`), a digit (`Password must contain at least one number`), a special character from ``!@#$%^&*()_+-=[]{};':"\|,.<>/?`` (`Password must contain at least one special character`).
- Email: required (`Email is required`) and well formed (`Email must be valid`). Login requires both fields (`Password is required`).
- `resetPassword` requires both fields: `Token is required`, `New password is required`.
- Timezones must be IANA ids, `UTC` included.
- `register`: timezone defaults to `UTC`. The account is unverified until `verifyEmail`. No token is returned. The email is sent within the request and a send failure rolls the account back.
- Verification link `{APP_URL}/verify-email?token=…`, valid 24 hours, single use.
- Reset link `{APP_URL}/reset-password?token=…`, valid 1 hour, single use. A new request invalidates earlier tokens. The token is never returned.
- `requestPasswordReset` always answers `Password reset token generated`. The email is sent from a stored queue after the response, so neither the result nor a send failure shows whether the account exists.
- Success messages: `Registration successful. Please check your email to verify your account.`, `Password reset successful`, `Email verified successfully`.
- `updateAccentColor`: `#RRGGBB`, or null to clear.
- `timezones`: IANA ids containing `/`, sorted. `UTC` is therefore absent.
- Sender `ToDue <noreply@ethandean.dev>`. Subjects `Verify your ToDue email address`, `Reset your ToDue password`.
- Login tokens are not revoked by a password reset.
