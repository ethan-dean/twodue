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
