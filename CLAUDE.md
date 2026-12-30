# twodue

Rust rewrite of todue. One repo for backend, web and mobile. Contract and plan live in `docs/`.

## Agent first
- No comments in any file type, including doc comments and GraphQL descriptions. Delete any you find.
- No `.skills/` folders.
- No unit tests. Verification is deterministic simulation and E2E only.
- `docs/` is lean and temporary. Delete a doc once code and E2E tests express it.
- Monorepo. Everything twodue needs lives here.
- Commit to `main`. No CI.

## Tiger Style
Source: https://github.com/tigerbeetle/tigerbeetle/blob/aea893f0298328321d57015d84717082358c2d2d/docs/TIGER_STYLE.md

Priorities in order: safety, performance, developer experience. The source's comment rules and Zig-specific rules do not apply.
- Simple explicit control flow. No recursion.
- Limit everything: loops, queues, retries, page sizes, ranges, timeouts, connections.
- Assert arguments, results and invariants, both what must hold and what must not. Average two assertions per function. One condition per assert.
- Operating errors are handled, every one. Programmer errors crash.
- Explicitly sized integers. No `usize` in domain types.
- Functions at most 70 lines, lines at most 100 columns, `rustfmt`, all warnings denied.
- Branching stays in the parent function, loops move into helpers.
- Names: no abbreviations, units and qualifiers last (`timeout_ms_max`).
- Smallest scope, no duplicated state, no aliases.
- Pass options to libraries explicitly instead of relying on defaults.
- Zero technical debt: fix a known defect before building on it.
- Do not add dependencies beyond the stack in `docs/architecture.md` without asking. Write small things ourselves.

## Pure functions
- Anything that can be a pure function is one.
- Every pure function name ends in `_pure`, or `Pure` in TypeScript.
- Use `const fn` where the compiler allows. The suffix applies either way.
- Every other function is a shell: it reads, calls `_pure` functions, and performs side effects.

## Deterministic simulation testing
Source: https://martinfowler.com/articles/deterministic-simulation-testing.html
- Time, randomness, IDs, network, database, NATS and email sit behind traits with a real and a simulated implementation.
- No direct clock or random calls outside the real adapters. Enforce with clippy `disallowed_methods`.
- The simulation runs on one thread and is driven by one seed. Domain code does not spawn tasks or sleep.
- No iteration over `HashMap` or `HashSet` where order can matter.
- Inject delays, drops, reorderings, partitions, crashes and lost uncommitted writes.
- Check safety invariants during the run and convergence after faults stop.
- A failure prints its seed. A fixed bug keeps its seed replaying so it cannot return.
- The simulated database does not run SQL. Keep logic in `_pure` functions, not in SQL; E2E covers the queries.

## End-to-end tests
- They do not block merges. They gate production deploys.
- A build deploys only after passing its own E2E suite.
- When a run finishes, the newest build is tested next; builds in between are not tested separately.
- On failure, an agent merges a fix. Deploys resume when a run passes.

## Before the first release
- Wire up logging and metrics, but emit nothing except for debugging.
- Simple authentication. No access management beyond users seeing only their own data.
