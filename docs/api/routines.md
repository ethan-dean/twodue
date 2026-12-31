# routines

## Operations
All events are `ROUTINE_CHANGED` with the action shown and the routine id. An import sends one `ROUTINE_CREATED` without an id.

| REST | GraphQL | Action | Errors |
|---|---|---|---|
| `GET /api/routines` | `routines` | | |
| `GET /api/routines/{id}` | `routine` | | R |
| `POST /api/routines` | `createRoutine` | `ROUTINE_CREATED` | `A routine with this name already exists` |
| `PUT /api/routines/{id}/name` | `updateRoutineName` | `ROUTINE_UPDATED` | R, duplicate name |
| `DELETE /api/routines/{id}` | `deleteRoutine` | `ROUTINE_DELETED` | R |
| `POST /api/routines/{routineId}/steps` | `createRoutineStep` | `ROUTINE_UPDATED` | R |
| `PUT /api/routines/{routineId}/steps/{stepId}/text` | `updateRoutineStepText` | `ROUTINE_UPDATED` | R, S |
| `PUT /api/routines/{routineId}/steps/{stepId}/notes` | `updateRoutineStepNotes` | `ROUTINE_UPDATED` | R, S |
| `PUT /api/routines/{routineId}/steps/{stepId}/position` | `updateRoutineStepPosition` | `ROUTINE_UPDATED` | R, S, `Step not found in routine` |
| `DELETE /api/routines/{routineId}/steps/{stepId}` | `deleteRoutineStep` | `ROUTINE_UPDATED` | R, S |
| `PUT /api/routines/{routineId}/schedules` | `setRoutineSchedules` | `ROUTINE_UPDATED` | R |
| `GET /api/routines/prompts/pending` | `pendingRoutinePrompts` | | |
| `POST /api/routines/prompts/{routineId}/dismiss` | `dismissRoutinePrompt` | `PROMPT_DISMISSED` | R |
| `POST /api/routines/{routineId}/quick-complete` | `quickCompleteRoutine` | `EXECUTION_COMPLETED` | R, `Routine already completed today` |
| `POST /api/routines/{routineId}/start` | `startRoutine` | `EXECUTION_STARTED`, also if already active | R |
| `GET /api/routines/{routineId}/active` | `activeRoutineExecution` | | R |
| `POST /api/routines/executions/{completionId}/steps/{stepId}` | `completeRoutineStep` | `STEP_COMPLETED` | E, `Cannot modify a finished routine execution`, `Step completion not found`, `Invalid action. Use 'complete' or 'skip'` |
| `POST /api/routines/executions/{completionId}/finish` | `finishRoutineExecution` | `EXECUTION_COMPLETED` | E, `Routine is already finished` |
| `POST /api/routines/executions/{completionId}/abandon` | `abandonRoutineExecution` | `EXECUTION_ABANDONED` | E, `Routine is already finished` |
| `GET /api/routines/{routineId}/analytics` | `routineAnalytics` | | R |
| `GET /api/routines/{routineId}/history` | `routineHistory` | | R |

R: `Routine not found`, `Unauthorized access to routine`. S: `Step not found`, `Step does not belong to this routine`. E: `Completion not found`, `Unauthorized access to completion`.

## Behaviour
- Name required (`Name is required`), unique per user. Step text required (`Text is required`). Notes optional, null clears.
- Other validation messages: `Position is required`, `Position must be non-negative`, `Position is out of range`, `Day of week is required`, `Day of week must be between 0 (Sunday) and 6 (Saturday)`, `Day of week must not repeat`, `Action is required`. Limits are in `conventions.md`.
- Success messages: `Routine deleted successfully`, `Step deleted successfully`, `Prompt dismissed`.
- Routines are ordered by name, steps by position, schedules by day, history by date.
- Step create without a position appends; with one it is the stored 1-based position. Reorder takes a non-negative 0-based index.
- Create, delete and reorder leave step positions numbered 1 to n.
- `dayOfWeek` is 0 (Sunday) to 6. Setting schedules replaces all; null or empty clears.
- Pending prompts: routines scheduled today with a `promptTime`, not dismissed today, not completed today. The client decides when the time has come.
- Dismissing twice changes nothing the second time.
- `startRoutine` returns the active execution if one exists, even from an earlier day. Otherwise it creates one with every step `PENDING`.
- `action` is `complete` or `skip`, case insensitive.
- Finish and abandon both set `completedAt`. Pending steps stay pending.
- Quick complete abandons any active execution and records a completed one. A null or empty `completedStepIds` completes every step; otherwise unlisted steps are skipped.

## Analytics
- `calendarData`: object of date to status; `COMPLETED` wins on a date with several runs.
- `totalCompletions`, `totalAbandoned`, step counts: within the range. Step counts consider completed runs only.
- `completionRate`: completions over scheduled days in the range, or all days if unscheduled, as a percentage. It can exceed 100.
- Step `completionRate`: completed over completed plus skipped, as a percentage.
- Streaks count consecutive calendar days with at least one completion, each date once, ignoring schedules and the range. The current streak ends today or yesterday.
