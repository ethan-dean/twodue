# Implementation plan

Requirements for the Rust backend. The contract in `docs/api/`, `architecture.md` and `migration.md` says what each service does; this file says what must be true when the work is done.

## Working rules
- Work top to bottom. A section starts when the one before it is complete.
- Tick a box only after seeing it hold in a run, not because the code was written.
- If a requirement is wrong or cannot be met, leave it unticked and write why beneath it. Do not reword it to fit.
- If the contract is wrong or ambiguous, read the todue source. If the answer would change client behaviour, ask.
- Commit to `main` when a section is complete.
- `CLAUDE.md` applies throughout.

## 1. Workspace
- [x] One Cargo workspace holds the four services, the shared code, the simulation and the E2E suite.
- [x] A clean checkout builds with no database, NATS or router running.
- [x] Formatting, clippy and all warnings are enforced as errors by one check command.
- [x] Direct clock, random, spawn and sleep calls outside the real adapters fail that check.
- [x] A comment in any source, schema, proto, SQL or config file fails that check.
- [x] One command starts the whole system locally (PostgreSQL, NATS, four services, router) from empty state, and one stops it and leaves nothing running. Docker is not needed for this.
- [x] Every setting comes from the environment, is validated at startup, and a missing one stops the process with its name. `.env.example` lists them all.
- [x] Build output stays small enough for this machine (under 9 GB of free disk).

## 2. Router proof
Done first because the contract depends on it. Uses a throwaway subgraph if needed.
- [x] The Hive Router version is pinned and its download is checksum verified.
- [x] The four schemas compose, and the router serves the result from a local file.
- [x] Subgraph error messages and `extensions.code` reach the client unchanged. Masking is on by default.
- [x] A subscription event travels from a subgraph through the router to a `graphql-ws` client.
- [x] A token in `connection_init` authenticates a subscription.
- [x] A token signed by a test key and served by JWKS is accepted, and the user id reaches the subgraph for queries, mutations and subscriptions.
- [x] A client cannot set the user id itself by sending the header or extension the router uses.
- [x] Public operations work with no token. The result of sending an expired token to `login` is known and does not lock a user out.
- [x] Missing, invalid and expired tokens give the client `UNAUTHENTICATED`. If the router uses another code, `conventions.md` states what the client sees.
- [x] A request just under 10 MB is accepted. The router's own limit (default 2 MB) sits above 10 MB so the contract's import message is the one returned.
- [x] `architecture.md` and `conventions.md` match what was found.

## 3. Shared foundations
- [x] Time, randomness, database, NATS, gRPC and email sit behind traits, each with a real and a simulated implementation.
- [x] Errors map to the four contract codes in one place. Internal details never reach a client.
- [x] Each service owns its migrations and applies them at startup to an empty database.
- [x] The outbox row commits with the change it describes. A rolled back change publishes nothing.
- [x] The relay survives a crash at any point without losing an event, and several relays can run at once.
- [x] Published outbox rows are cleaned up, so the table stays bounded.
- [x] A subscription receives only its own user's events, in every instance of a service.
- [x] A slow or stuck subscriber is disconnected and does not slow others.
- [x] Every queue, pool, retry, timeout and connection count has an explicit limit.
- [x] Shutdown finishes in-flight requests and closes connections within a set time.
- [x] Each service reports whether it is alive and whether it is ready.
- [x] Logging and metrics are wired and silent unless debugging is switched on. Passwords, tokens and todo text are never logged.

## 4. Simulation
- [x] One seed decides everything in a run: the same seed gives an identical trace twice.
- [x] Faults cover delay, drop, duplicate, reorder, partition, crash and lost uncommitted writes.
- [x] Random users perform random valid and invalid operations across all four services.
- [x] A simple reference model of the contract runs alongside, and any difference fails the run.
- [x] A failure prints its seed and the command to replay it.
- [x] Seeds of fixed bugs are stored and replayed on every run.
- [x] A deliberately introduced bug in each service is caught, then removed.
- [x] The default run finishes in under a minute using all cores. A longer run is available by option.

## 5. Identity
- [x] Every operation in `api/identity.md` behaves as written, with its exact messages.
- [x] Passwords are stored only as salted hashes from a modern password hashing function.
- [x] Hashing does not stall other requests.
- [x] `login` and `requestPasswordReset` do not show, by message or by obvious timing, whether an email is registered.
- [x] Verification and reset tokens are unguessable, stored hashed, expire, and work once even when used twice at the same moment.
- [x] Two simultaneous registrations of one email create one account.
- [x] A failed verification email leaves no account behind.
- [x] The signing key survives restarts, never appears in the repo or logs, and JWKS serves only its public half.
- [x] Timezone changes and the periodic snapshot reach the services that need them.

## 6. Todos
- [x] Every operation in `api/todos.md` behaves as written, with its exact messages and events.
- [x] Recurrence is correct for all five types across month ends, leap years and year boundaries.
- [x] "Today" follows the user's timezone, including on days with a clock change.
- [x] Rollover runs once per user per day, even when many requests arrive together.
- [x] After any operation, stored positions on a date are 1 to n with no gaps, and unfinished items come before finished ones.
- [x] A recurring todo and instance date never has two stored todos, even under simultaneous requests.
- [x] A skipped instance never comes back.
- [x] A finished todo is never removed by "delete all future" or by rollover.
  - The todo named in `deleteTodo` is itself deleted even if finished, as in todue. Only the other finished instances are protected.
- [x] The timezone cache is used when warm, filled from identity when cold, and recovers after NATS or identity is unavailable.
- [x] `User.lastRolloverDate` resolves, including on the `login` response.

## 7. Lists
- [x] Every operation in `api/lists.md` behaves as written, with its exact messages and events.
- [x] List names stay unique per user under simultaneous requests.
- [x] After any operation, item positions are 1 to n with no gaps.

## 8. Routines
- [x] Every operation in `api/routines.md` behaves as written, with its exact messages and events.
- [x] A routine has at most one active execution, even under simultaneous starts.
- [x] A finished or abandoned execution never changes.
- [x] After any operation, step positions are 1 to n with no gaps.
- [x] Deleting a step has the same effect on past executions and analytics as in todue.
- [x] Analytics, streaks and pending prompts match the contract across timezones and range edges.

## 9. Import and export
- [x] Export returns every field in `migration.md`, in the same shape as todue.
- [x] A file in todue's export format imports with correct counts, and exporting again gives the same data apart from ids and export time.
- [x] A TeuxDeux file imports by the rules in `migration.md`.
- [x] A bad record adds a warning and does not stop the import. Import bounds return their contract messages.
- [x] A failure in one service is reported as `success: false`, says what may already be imported, and is not retried.
- [x] A 100000 record import finishes within the request timeout without exhausting memory.

## 10. End to end
- [x] The suite runs against the real router, services, PostgreSQL and NATS, using only the public API. Email goes to a local stand-in for Resend.
- [x] Every query, mutation and subscription is called at least once, and a check fails if one is not.
- [x] Every error message in the contract is produced at least once, or listed with the reason it cannot be.
- [x] Every SQL statement is exercised, since the simulation does not run SQL.
- [x] No operation lets one user read, change or receive events about another user's data.
- [x] Each subgraph's live schema matches its file in `docs/api/`.
- [x] Restarting a service, NATS or PostgreSQL during use recovers without manual steps.
- [x] Tests share no state, run in parallel, and pass ten times in a row.
- [x] The result is recorded against the exact build tested, so a deploy can refuse a build without a pass.

## 11. Final validation
Run from a fresh clone, after everything above is ticked.
- [x] The check command, the default simulation, a long simulation over new seeds, and the E2E suite all pass.
- [x] Each contract table and behaviour rule in `docs/api/` has been read again beside the code, and every difference fixed.
- [x] The nine changes from todue in `conventions.md` are each confirmed by a named simulation check or E2E test.
- [x] Repo rules hold: no comments, no unit tests, no CI, no `.skills/`; pure functions carry `_pure` and functions with that suffix are pure.
- [x] No dependency outside the stack in `architecture.md` was added without approval.
  - Beyond the list as first written: `tonic-prost` and `tonic-prost-build`, which tonic 0.14 split out of `tonic` and `tonic-build`, and two npm build tools that compose the router schema, `@theguild/federation-composition` (named in the approved contract plan) and its peer `graphql`. Neither npm package runs in production.
- [x] No secret is in the repo or its history.
- [x] Memory use of the whole system, idle and under load, is measured and written below.
- [x] A short report lists what passed, with commands and seeds, and anything left unticked.

### Results
Measured on 6 cores and 8 GB, release build, from a fresh clone.

| Memory (MB) | Idle | 40 busy users | After a 100000 record import and export |
|---|---|---|---|
| Whole system | 94 | 150 | 414 |
| Router | 32 | 56 | 105 |
| identity | 11 | 16 | 208 |
| todos | 9 | 21 | 44 |
| lists | 7 | 12 | 12 |
| routines | 10 | 15 | 15 |
| PostgreSQL | 6 | 6 | 6 |
| NATS | 19 | 24 | 24 |

PostgreSQL excludes its disk cache and most of its shared memory.

- `./verify.sh`: check, simulation of stored seeds 9 and 536 and seeds 1 to 3000, simulation of 20000 new seeds from 1798587613733567, one end-to-end pass.
- `simulation new 40000` from 1798578554594741.
- `end_to_end run 10`: ten passes in a row.
- The nine changes from todue: the nine scenarios in `crates/end_to_end/src/scenarios/changes.rs`, one each, in the order of `conventions.md`.
- Contract messages that cannot be produced, with reasons: `UNREACHABLE` in `crates/end_to_end/src/coverage.rs`.

## Not in this plan
- Production deploy, which will use Docker. todue's server runs it with a 420 MB memory limit; twodue needs PostgreSQL, NATS, four services and a router. The memory figure from section 11 decides where it can run.
- Moving `web/` and `mobile/` into this repo and onto the new API.
- Moving real user data, and sending real email through Resend.
