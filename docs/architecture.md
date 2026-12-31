# Architecture

## Stack
Rust, tokio, Cargo workspace. axum, async-graphql, async-graphql-axum with DataLoader. Hive Router. tonic, tonic-build, prost. PostgreSQL through sqlx. NATS and JetStream through async-nats. arc-swap. Email through Resend.

Web: plain TypeScript with no runtime dependencies, built by Vite. Requests and events go through two small modules of our own, `web/src/services/api.ts` and `eventService.ts`, not a GraphQL library. The browser suite uses playwright-core with the system's Chromium.

iPhone: Swift and SwiftUI with Apple's frameworks only.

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
- Versions: todos, lists and routines each keep one number per account in their `versions` table. An edit names the number it produces and is refused if another device was first. The check, the change, the new number and the event share one transaction under the account's write lock. `docs/api/conventions.md` has the rules clients follow.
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
- Only listed queries run. `web/operations.graphql` and `mobile/operations.graphql` hold every query the apps use. `node router/compose.mjs` checks them against the contract and writes `router/operations.json`, plus the ids each app sends as `extensions.id`, over HTTP and WebSocket. Query text is refused.
- Ids are hashes of the query, and `compose.mjs` never removes one, because installed iPhone apps keep sending old ids. A contract change that breaks a listed query fails the check. `compose.mjs --prune` removes the unused ones: only when no older app is still in use.
- `./dev.sh up` starts a second router on port 4114 that accepts any query, for the test suites. It is not in the images.
- `router/supergraph.graphql` is composed from `docs/api/*.graphql` by `node router/compose.mjs`. The check command fails if it is stale.

The web app in `web/` is static files served by the front proxy on the same origin as `/graphql` and `/ws`, so it has no address settings. The proxy also falls back to `index.html` for the routes used in email links: `/verify-email`, `/reset-password`.

- `src/core/` is the small base everything else uses: `State` and `watch` redraw only what reads a changed value, at most once per frame; `Scope` ends listeners, timers and watchers when a part of the page goes; `each` keeps a list on screen in step by key without touching the focused row; `drag` moves rows by position only. User text is set as text, and the lint rules refuse HTML insertion.
- `src/stores/` holds one store per area. A `Ledger` keeps what the server confirmed plus the changes still being sent, one at a time and in order. The screen shows both. When a change fails, it and the changes waiting behind it are taken out and everything loaded is read again. It also keeps the version of each loaded day, list and routine: this decides what a change is sent with, which events matter, and whether a read is taken or asked again. After a burst of changes the affected parts are read once.
- The sync icon in the header shows for half a second when the server's content differs at the same version, which means the app worked something out wrongly. Recurring todos that only the server works out, prompts and statistics do not count.
- New rows have a temporary key that later changes wait on, and keep it when the real id arrives.
- The seven days around the selected one are always read, so switching between 1, 3, 5 and 7 days only changes how many show. Days one view step either side of those are read ahead, days further than two steps are dropped, and pointing at a list or routine reads it.
- Icons in `src/icons/` are lucide's shapes, under the licence in `public/lucide-license.txt`.

The iPhone app in `mobile/` uses the same `/graphql` and `/ws`. `TwodueKit` holds its logic and compiles without Apple-only code; `Twodue` holds the screens. It follows the same version rules as the web app, including the sync icon. The token is in the Keychain; recent todos, lists and routines are saved on the phone with their versions, for reading offline. Saved data in an older format is discarded and read again. It is not part of the Docker deploy. See `mobile.md`.

## Import and export
identity calls todos, lists and routines over gRPC, with message size limits raised to fit a 10 MB import. Import spans three databases and is not atomic: a failure can leave part of the data imported, and running it again duplicates that part. Import calls are not retried automatically. See `migration.md`.

## Deploy
Production runs in Docker with `compose.yaml`. Development runs the same programs as ordinary processes through `./dev.sh` and does not need Docker. Nothing in the repo may depend on Nix.

Two images come from one `Dockerfile`:

| Image | Holds |
|---|---|
| `twodue/backend` | the four services and Hive Router; each container runs one of them |
| `twodue/web` | the built web app and Caddy, the only container with published ports. It sends `/graphql` and `/ws` to the router and serves the web app for every other path |

PostgreSQL and NATS use their official images at the versions the end-to-end suite runs against. The backend containers have a read-only disk.

**Gate.** The `tested` stage runs the end-to-end suite on the exact binaries that go into the image, so a backend image cannot be built from a failing build. The `web_tested` stage then starts those binaries, serves the built web app through the real `deploy/Caddyfile`, and runs the browser suite in `web/end_to_end/` with Chromium. The web image is copied out of that stage. `deploy.sh` builds both images before it sends anything, so either suite failing stops the deploy. Docker reuses each result until something copied into its stage changes.

**First deploy.** The server needs Docker with Compose, and `openssl`.
1. `./deploy.sh USER@HOST` copies the configuration to `~/twodue`, creates the database password and signing key, and stops.
2. On the server, fill in `~/twodue/.env`: `RESEND_API_KEY`, `APP_URL`, and how the site is reached. By default Caddy listens on `127.0.0.1:8080` for a proxy that already handles HTTPS. To let Caddy handle HTTPS itself, set `SITE_ADDRESS` to the domain, `HTTP_BIND=80` and `HTTPS_BIND=443`.
3. Run `./deploy.sh USER@HOST` again.

**Trying the images on one machine.** `./local.sh up` builds the same images and runs them with the same `compose.yaml` on http://localhost:8080, with its own database. Emails are caught instead of sent: `./local.sh link EMAIL` prints the links sent to an address. `./local.sh down` stops it and `./local.sh erase` also deletes its data. The first build takes a while, as it runs both end-to-end suites.

**Behind nginx.** Keep the default `HTTP_BIND` and send the domain to it, with WebSocket upgrades:

```
location / {
    proxy_pass http://127.0.0.1:8080;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection "upgrade";
    proxy_read_timeout 120s;
    client_max_body_size 12m;
}
```

**Later deploys.** `./deploy.sh USER@HOST` with a clean working tree. Images are tagged with the commit, sent over SSH, and started; the command waits until every container is healthy. There is a short interruption while containers are replaced.

**Going back.** On the server run `deploy/prepare.sh OLD_TAG && docker compose up --detach --wait`. Images are kept for 30 days. Migrations are not undone.

**Another processor type.** If the server is not the same type as this machine, clone the repo on the server, run `deploy/prepare.sh TAG`, then `docker compose build && docker compose up --detach --wait`. Building needs several GB of memory.

**What to keep.** `~/twodue/.env`, `~/twodue/secrets/` and the `twodue_postgres` volume. Losing the key only logs everyone out. Nothing backs up the database yet.

The backend stages do not copy `web/`, so a frontend change reruns only the browser suite. A backend change reruns both.

The `MALLOC_*` settings make glibc return memory after password hashing and large imports; without them identity keeps several hundred MB.

`end_to_end gate` also works outside Docker: passes are recorded in `.local/end_to_end_passes/` under a hash of the binaries and router configuration.
