# todos

## Operations
T = `TODOS_CHANGED` with the changed dates, R = `RECURRING_CHANGED`.

| REST | GraphQL | Event | Errors |
|---|---|---|---|
| `GET /api/todos` | `todos` | R when it rolls over, otherwise none | neither `date` nor both range ends |
| `POST /api/todos` | `createTodo` | T, or R if it recurs | |
| `PUT /api/todos/{id}/text` | `updateTodoText` | T, or R if the new text recurs | A |
| `PUT /api/todos/{id}/position` | `updateTodoPosition` | T | A, `Todo not found in list` |
| `PUT /api/todos/{id}/assigned-date` | `updateTodoAssignedDate` | T with both dates | A |
| `POST /api/todos/{id}/complete` | `completeTodo` | T | A |
| `POST /api/todos/{id}/uncomplete` | `uncompleteTodo` | T | A |
| `DELETE /api/todos/{id}` | `deleteTodo` | all future: R. Otherwise T | A |
| `POST /api/todos/virtual/complete` | `completeVirtualTodo` | T | B |
| `POST /api/todos/virtual/update-text` | `updateVirtualTodoText` | T | B |
| `POST /api/todos/virtual/update-position` | `updateVirtualTodoPosition` | T | B |
| `POST /api/todos/virtual/update-assigned-date` | `updateVirtualTodoAssignedDate` | T with both dates | B |
| `DELETE /api/todos/virtual` | `deleteVirtualTodo` | all future: R. Otherwise T | B |

An import sends R.

A: `Todo not found`, `Unauthorized access to todo`. B: `Recurring todo not found`, `Unauthorized access`.

Success messages: `Todo deleted successfully`, `Virtual todo deleted successfully`.

Validation messages: `Text is required`, `Assigned date is required`, `Position is required`, `Position is out of range`, `Target date is required`, `Recurring todo ID is required`, `Instance date is required`. Limits are in `conventions.md`.

## Model
- `assignedDate` is where the todo shows now. `instanceDate` is the occurrence it came from and never changes.
- A virtual todo is a computed recurrence instance: `id` null, `position` 0, `isVirtual` true. It becomes a stored todo (materialized) when acted on. At most one stored todo per recurring todo and instance date.
- A skipped instance (recurring todo, date) is never generated again.

## Recurrence
- Detected only at the end of the text, case insensitive, preceded by whitespace: `every day`, `every week`, `every other week`, `every month`, `every year`. The phrase is stripped.
- Parsed by `createTodo` and `updateTodoText`. Not parsed by `updateVirtualTodoText`.
- An instance exists on a date on or after the start date when: daily, always; weekly, a multiple of 7 days; biweekly, of 14; monthly, same day of month clamped to month length, the start date included; yearly, same month and day, the start date included; a 29 February start falls on 28 February in common years.
- A recurring todo is active while `endDate` is null or not before the date.

## Reading
- A single date returns stored todos, plus virtual ones if the date is today or later. Past dates show stored todos only.
- Order: by position. Virtual todos (0) come first; ties keep unfinished before finished, then id.
- A range is ordered by assigned date, then the same.

## Rollover
Runs inside `todos` when the requested date is today, or the range contains today, and it has not run yet today. This query writes data.
1. Unfinished todos from earlier dates move to today with `isRolledOver` true, at positions from 1, most recent source date first.
2. Except: an earlier instance of a recurring todo that also occurs today is deleted.
3. Source dates are renumbered.
4. Today's recurring instances are materialized or repositioned after the rolled ones.
5. Then today's other unfinished todos, then finished ones.

Missed occurrences that were never materialized are not created. The last rollover date is stored per user. Each rollover raises the version by one and sends R, even if no todo moved.

## Positions
- Stored positions are 1-based per user and date. The `position` argument of the reorder mutations is a 0-based index into the displayed list.
- `createTodo` without a position appends. With one, if it is at most the number of virtual todos on that date they are all materialized first; otherwise that number is subtracted. Todos at or after the result shift down.
- Recurring `createTodo` for today or an earlier date stores the first instance on that date. For a later date it returns a virtual todo and stores only the recurrence.
- Reorder materializes all virtual todos first if the target index is among them, then renumbers from 1. A move that would cross between unfinished and finished items is ignored and returns the todo unchanged.
- Complete moves the todo to the top of the finished section. Uncomplete moves it to the bottom of the unfinished section.
- Delete renumbers the date.
- Moving to another date places the todo at the end of the unfinished items, clears `isRolledOver`, and renumbers both dates.

## Editing recurring instances
- Editing the text or moving the date of an instance skips that instance and detaches the todo. The recurrence continues.
- If the new text has a recurrence phrase, a new recurrence starts on the assigned date and the todo joins it.
- `updateVirtualTodoText` also materializes the other virtual todos of that date to keep their order.
- `updateVirtualTodoPosition` on a future date, with a target index not beyond the count of non-recurring todos, materializes all that date's instances before reordering.

## Delete
- One instance: skip it, delete the stored todo if any.
- All future: end the recurrence the day before the instance date and delete unfinished stored instances from that date on. Finished ones stay, except the one named in `deleteTodo`, which is always deleted.
