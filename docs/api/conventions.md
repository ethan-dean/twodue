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

## Events
Each subscription delivers `{ type, data, timestamp }`, the shape of today's WebSocket message. Clients refetch; events carry no records. Events are sent only after commit.

| Subscription | Types |
|---|---|
| `todoEvents` | `TODOS_CHANGED` (refetch `data.date`), `RECURRING_CHANGED` (refetch all visible dates) |
| `laterListEvents` | `LATER_LIST_CHANGED` |
| `routineEvents` | `ROUTINE_CHANGED` |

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
