# Architecture

## Stack
Rust, tokio, Cargo workspace. axum, async-graphql, async-graphql-axum with DataLoader. Hive Router. tonic, tonic-build, prost. PostgreSQL through sqlx. NATS and JetStream through async-nats. arc-swap. Email through Resend.

Supporting libraries: argon2, jsonwebtoken, rsa, sha2, rand, chrono, chrono-tz, serde, serde_json, reqwest with rustls, tracing, metrics, async-trait, futures, tokio-tungstenite.

## Services

| Service | Owns |
|---|---|
| identity | users, email verification, password reset, email sending, JWT signing, JWKS, import and export orchestration |
| todos | todos, recurring todos, skipped instances, rollover, last rollover date, positions |
| lists | later lists and their items |
| routines | routines, steps, schedules, executions, step completions, prompt dismissals, analytics |

PostgreSQL is new and starts empty: no schema or data is carried over from todue's MySQL. One database per service. No service reads another's database. Other services store `user_id` with no foreign key.

## Communication
- Client to Hive Router: GraphQL over HTTP, and `graphql-ws` for subscriptions.
- Service to service, synchronous: gRPC.
- Change events: the mutation and an `outbox_events` row commit in one transaction. A relay claims rows with `FOR UPDATE SKIP LOCKED` and publishes to JetStream. Each subgraph instance consumes its own service's events and feeds its subscription resolvers, filtered by user. Delivery is at least once; events are refetch signals, so duplicates are harmless.
- User timezone: identity publishes upsert deltas and a full snapshot every minute. todos and routines hold it in `ArcSwap`. On a cache miss they call identity over gRPC.

The timezone cache is eventually consistent: a query sent immediately after `updateTimezone` can briefly use the old zone.

## Auth
- Identity signs JWTs with an asymmetric key, `sub` is the user id, lifetime 7 days.
- Identity serves JWKS. Hive Router validates tokens against it. Only RS256 is accepted.
- Public operations: `register`, `login`, `requestPasswordReset`, `resetPassword`, `verifyEmail`. All others require a token.
- Subgraphs are reachable only from inside the deployment and trust the router. `User.lastRolloverDate` is resolved from the entity key, including on the unauthenticated `login` response.

## Router configuration
`router/router.yaml`, checked against Hive Router 0.6.2:
- The router turns a valid token into the `x-user-id` header, overwriting anything the client sent. A missing, invalid or expired token becomes an empty header, so the request continues as anonymous and the subgraph answers `UNAUTHENTICATED`. This is why an old token never blocks `login`.
- Subgraph WebSocket connections receive the same value in their `connection_init` payload. Client tokens never reach a subgraph.
- Subgraph error messages pass through unmasked. Of the error extensions only `code` is kept.
- Body limit 12 MB, above the 10 MB import limit so subgraphs return the contract's message.
- Request deduplication to subgraphs is off, so two users never share a response.
- 1000 long-lived connections. Limits on depth, aliases, tokens and header size.
- Introspection is off. CORS allows the production web domains and local dev ports.
- `router/supergraph.graphql` is composed from `docs/api/*.graphql` by `node router/compose.mjs`. The check command fails if it is stale.

The web app is static files served by the front proxy, which also falls back to `index.html` for the routes used in email links: `/verify-email`, `/reset-password`.

## Import and export
identity calls todos, lists and routines over gRPC, with message size limits raised to fit a 10 MB import. Import spans three databases and is not atomic: a failure can leave part of the data imported, and running it again duplicates that part. Import calls are not retried automatically. See `migration.md`.

## Deploy
The deploy target is Docker, set up later. Development happens on NixOS, but nothing in the repo may depend on Nix: every service is a plain Linux binary configured only by environment variables, writing nothing to local disk, so each fits one image. Local runs start PostgreSQL, NATS and the router as ordinary processes.

The `MALLOC_*` settings in `.env.example` belong in every image. They make glibc return memory after password hashing and large imports; without them identity keeps several hundred MB.

`end_to_end` records each pass in `.local/end_to_end_passes/` under a hash of the four service binaries and the router configuration. `end_to_end gate` exits non-zero unless the current build has a pass. The deploy step must call it.

The E2E gate is described in `CLAUDE.md`.
