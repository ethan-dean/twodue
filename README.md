# twodue

Rust rewrite of todue: the backend, the web app and the iPhone app.

```
./dev.sh up      build and start everything on ports 4100 to 4114
./dev.sh down    stop it
npm run dev --prefix web    the web app on http://localhost:5173, after ./dev.sh up
./local.sh up    build and run the server's Docker images on http://localhost:8080
./dev.sh check   formatting, lints and repo rules
./verify.sh      the check, the simulations and both end-to-end suites
mobile/check.sh  compiles the iPhone app's logic and lints its Swift

target/debug/simulation                     stored seeds and 3000 fixed seeds
target/debug/simulation new COUNT           fresh seeds
target/debug/simulation replay SEED         one seed with its trace
target/release/end_to_end run COUNT         full passes in a row
target/release/end_to_end only TEXT         scenarios whose name contains TEXT
target/release/end_to_end gate              fails unless this build has passed

cargo build --release --workspace && npm run build --prefix web    before the browser suite
npm run end_to_end --prefix web -- TEXT     browser scenarios whose name contains TEXT
```

Runs on Linux and macOS. Needs Rust, a C compiler, protoc, PostgreSQL, NATS server and Node on the path. `./verify.sh` also needs `chromium` on the path, or its location in `CHROMIUM`.

Deploy with `./deploy.sh USER@HOST`. First-time setup is in the Deploy section of the architecture.

- Rules: [CLAUDE.md](CLAUDE.md)
- Plan: [docs/plan.md](docs/plan.md)
- Architecture: [docs/architecture.md](docs/architecture.md)
- API contract: [docs/api/conventions.md](docs/api/conventions.md)
- iPhone app: [docs/mobile.md](docs/mobile.md)
- Data move: [docs/migration.md](docs/migration.md)

## Temporary: first Mac test run and first deploy
Delete this section once both are done.

### Mobile tests on the Mac
Install Xcode 16 or newer with an iPhone simulator, then run from the repo:

```
brew install rust protobuf postgresql@17 nats-server node
export PATH="$(brew --prefix postgresql@17)/bin:$PATH"
./dev.sh up
mobile/test.sh
./dev.sh down
```

Without a Mac of your own, `mobile/remote.sh` does all of this on another Mac over SSH. The simulator needs no Apple account. Details are in `docs/mobile.md`.

### Deploying
Docker Compose runs several containers. The web one includes Caddy, so nginx is not needed.

1. Install Docker with Compose, and `openssl`, on the server. Point the DNS for `twodue.ethandean.dev` at it.
2. Run `./deploy.sh USER@HOST`. The first run creates `~/twodue/.env` and a signing key on the server, then stops.
3. In that `.env`, set `RESEND_API_KEY`. The sending domain, `ethandean.dev`, must be verified in Resend.
4. Choose how the site is reached:
   - Ports 80 and 443 are free: set `SITE_ADDRESS=twodue.ethandean.dev`, `HTTP_BIND=80` and `HTTPS_BIND=443`. Caddy gets the HTTPS certificate itself.
   - Something else uses them, such as nginx: keep the defaults and have it handle HTTPS and forward the domain to `127.0.0.1:8080`. An nginx block is in `docs/architecture.md`.
5. Run `./deploy.sh USER@HOST` again. Use the same command for later updates.

If your computer and the server have different processor types, build on the server instead.
