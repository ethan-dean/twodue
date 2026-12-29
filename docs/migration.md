# Moving data from todue

twodue runs on a new, empty PostgreSQL database. Data moves only through export from todue and import into twodue. Users register again, verify their email and set a new password.

## Format
todue export, `version` `"1.0"`:

| Key | Fields |
|---|---|
| root | `version`, `exportedAt`, `userTimezone`, `todos`, `recurringTodos`, `skipRecurring`, `laterLists`, `routines` |
| `todos[]` | `id`, `text`, `assignedDate`, `instanceDate`, `position`, `recurringTodoRef`, `isCompleted`, `completedAt`, `isRolledOver` |
| `recurringTodos[]` | `id`, `exportRef`, `text`, `recurrenceType`, `startDate`, `endDate` |
| `skipRecurring[]` | `recurringTodoRef`, `skipDate` |
| `laterLists[]` | `id`, `listName`, `todos[]` of `id`, `text`, `isCompleted`, `completedAt`, `position` |
| `routines[]` | `id`, `name`, `steps[]` of `id`, `text`, `notes`, `position`; `schedules[]` of `dayOfWeek`, `promptTime` |

`recurringTodoRef` points at `exportRef`, not `id`.

## Import rules
- Every record in the file is created as a new row with a new id. Ids in the file are not stored or matched against existing rows.
- Importing the same file again creates duplicates.
- A duplicate list or routine name gets ` (1)`, ` (2)` and so on.
- A bad record adds a warning and the import continues.
- A warning reads `Failed to import {kind}: {text} - {reason}`.
- A file that cannot be read returns `success: false` with `Failed to parse Todue data: {reason}`, `Failed to parse TeuxDeux data: {reason}` or `No workspaces found in TeuxDeux export`, and nothing is imported.
- A service failing part way returns `success: false` with `Import failed while saving {part}, which may or may not have been saved.`, the parts already imported, and advice to check before importing again.
- `userTimezone` is not applied.
- No events are emitted; the client refetches after import.

## TeuxDeux
`format: TEUXDEUX` reads `workspaces[]` with `calendar_todos`, `recurring_todos` and `list_sets[].lists[].todos`.
- `recurrence_rule` maps `FREQ=DAILY`, `WEEKLY` (with `INTERVAL=2`, biweekly), `MONTHLY`, `YEARLY`; others are skipped with a warning.
- Non-empty `details` is appended to the text as ` [details]`.
- Todos are appended to their date in `position` order. Each list becomes `{set name}: {list name}`.
- Missing or unreadable dates become today.

## Not carried over
todue's export omits these, so they are lost unless todue's export is extended first:
- routine executions and step completions, and with them history, streaks and analytics
- prompt dismissals
- accent colour
- last rollover date
