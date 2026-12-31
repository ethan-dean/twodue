# API conventions

Behaviour matches todue unless listed under Changes from todue or stated in a service doc. `{identity,todos,lists,routines}.graphql` are the subgraph schemas.

## Types
| Scalar | Format |
|---|---|
| `Int` ids | positive 32-bit integers, as today; numbered afresh in the new database |
| `Date` | `YYYY-MM-DD` |
| `DateTime` | RFC 3339 UTC |
| `Time` | output `HH:mm:ss`, input also accepts `HH:mm` |
| `JSON` | arbitrary JSON |

"Today" means the current date in the user's timezone.

## Auth
`Authorization: Bearer <token>` over HTTP. Over WebSocket the same value goes in the `connection_init` payload.

## Queries
The router runs only the queries listed in `router/operations.json`, named by `extensions.id` in the request or the `subscribe` payload. Other requests fail with `PERSISTED_DOCUMENT_ID_REQUIRED` or `PERSISTED_DOCUMENT_NOT_FOUND`. See `architecture.md`.

## Errors
GraphQL `errors[0].message` carries todue's string. `errors[0].extensions.code`:

| Code | todue equivalent |
|---|---|
| `BAD_REQUEST` | 400 |
| `CONFLICT` | 409, "The data was modified by another request. Please try again." |
| `UNAUTHENTICATED` | missing, invalid or expired token |
| `INTERNAL` | 500, "An unexpected error occurred. Please try again." |

Invalid input returns `BAD_REQUEST` with a message naming the problem.

The message for `UNAUTHENTICATED` is `Authentication required`. A subscription without a valid token receives it as a `next` message holding the error, followed by `complete`; the socket stays open.

The router itself rejects malformed or oversized operations before any service sees them, with its own codes, for example `PAYLOAD_TOO_LARGE_CONTENT_LENGTH` over 12 MB, where it may also close the connection while the client is still sending. `SUBREQUEST_HTTP_ERROR` means a service is down. Clients treat any other code like `BAD_REQUEST`.

## Versions
An account has one version number each for todos, lists and routines. All three start at 0.

- Every mutation in `todos.graphql`, `lists.graphql` and `routines.graphql` takes `version`: the last version the client knows, plus one. The service checks and stores it in the same transaction as the change. Any other number is refused with `CONFLICT` and changes nothing. The rules for texts, names, notes, schedules and a blank action are checked before the version, everything else after it.
- An accepted mutation raises the version by exactly one, even if it changes nothing, and sends exactly one event. A refused one does neither.
- The daily rollover raises the todos version by one and sends an event. An import does the same for each area it writes to, without taking a version.
- Every query of these areas returns `{ version, data }`, taken from one snapshot. `User.lastRolloverDate` has no version.
- Account data has no version.

A client keeps the version of each part it has loaded: a day, a list, a routine. It sends the lowest of them plus one. What it does with a read of a part:

| Version read | Action |
|---|---|
| none known yet | take it |
| higher | take it, and read the loaded parts that are now behind |
| same, same content | nothing |
| same, different content | take it and show the sync icon for half a second |
| lower | ask again; after five lower answers in a row, take what the server says and read everything again |

- Clients send the changes of an area one at a time. When one fails for any reason, the changes waiting behind it are dropped too.
- `CONFLICT` means another device changed something first. The client shows the message and reads again.
- After an error that leaves it unknown whether the change was saved, the client undoes the change, shows the error and reads again.

## Events
Each subscription delivers `{ type, version, data, timestamp }`. Clients refetch; events carry no records. Events are sent only after commit, one for each version. `version` is the version the change produced.

What a client does with an event, for each part it has loaded:
- The part is at the event's version or above: nothing. This covers the client's own changes.
- The part is exactly one version below and the event does not name it: it is now at the event's version.
- Otherwise: read it.

After reconnecting, and when the user returns to the app, a client reads everything it has loaded.

| Subscription | Types |
|---|---|
| `todoEvents` | `TODOS_CHANGED` names `data.dates`; `RECURRING_CHANGED` names every date |
| `laterListEvents` | `LATER_LIST_CHANGED`; `data.listId` is null after an import |
| `routineEvents` | `ROUTINE_CHANGED`; `data.routineId` is null after an import |

## Client changes

| Today | twodue |
|---|---|
| REST calls (web `services/*Api.ts`, mobile `services/*_api.dart`) | GraphQL operations per the service tables |
| SockJS and STOMP (web), hand-written STOMP frames (mobile) | `graphql-ws`, three subscriptions on one socket |
| Token in the `/ws` query string, subscribe to `/user/{id}/queue/updates` | token in `connection_init`, no user id in the request |
| Logout on HTTP 401 | logout on `UNAUTHENTICATED` |
| Errors read from `response.data.message` | read from `errors[0].message` |
| HTTP 204 for no active execution | `null` |
| Null fields omitted from JSON | null fields present as `null` |
| `TodoExport` and import bodies | `JSON` scalar, same shapes |
| `requestPasswordReset` returns `token` | returns `message` only; no client reads the token |
| Stored ids and token | discard on cutover; clear the mobile SQLite cache |

Field names, id types, argument meanings and `calendarData` as a date-keyed object are unchanged.

## Changes from todue
- Edits carry a version, see Versions.
- Monthly and yearly recurrences include their start date.
- A recurring todo created for a past date has its first instance on that date.
- Moving a todo to another date places it at the end of the unfinished items.
- Streaks count each date once.
- Routine step positions stay contiguous.
- Invalid input returns its validation message.
- Unknown timezones are rejected.
- `requestPasswordReset` succeeds whether or not the email is registered.
- Inputs are bounded, see Limits.

## Limits
Exceeding a limit returns `BAD_REQUEST`. Lengths are in characters.

| Input | Maximum | Message |
|---|---|---|
| todo and list item text | 500 | `Text must be at most 500 characters` |
| routine step text | 500 | `Text must be at most 500 characters` |
| routine step notes | 10000 | `Notes must be at most 10000 characters` |
| list name | 100 | `List name must be at most 100 characters` |
| routine name | 255 | `Name must be at most 255 characters` |
| `todos` range | 62 days | `Date range must be at most 62 days` |
| analytics and history range | 366 days | `Date range must be at most 366 days` |
| import request | 10 MB | `Import must be at most 10 MB` |
| import records | 100000 | `Import must be at most 100000 records` |
| open subscriptions per user | 32 of each kind | `Too many open subscriptions` |

A range whose end is before its start returns `End date must not be before start date`.
