# twodue

Rust rewrite of todue: the backend and the web app.

```
./dev.sh up      build and start everything on ports 4100 to 4113
./dev.sh down    stop it
npm run dev --prefix web    the web app on http://localhost:5173, after ./dev.sh up
./dev.sh check   formatting, lints and repo rules
./verify.sh      the check, the simulation, a long simulation and the end-to-end suite

target/debug/simulation                     stored seeds and 3000 fixed seeds
target/debug/simulation new COUNT           fresh seeds
target/debug/simulation replay SEED         one seed with its trace
target/release/end_to_end run COUNT         full passes in a row
target/release/end_to_end only TEXT         scenarios whose name contains TEXT
target/release/end_to_end gate              fails unless this build has passed
```

Needs Rust, a C compiler, protoc, PostgreSQL, NATS server and Node on the path.

Deploy with `./deploy.sh USER@HOST`. First-time setup is in the Deploy section of the architecture.

- Rules: [CLAUDE.md](CLAUDE.md)
- Plan: [docs/plan.md](docs/plan.md)
- Architecture: [docs/architecture.md](docs/architecture.md)
- API contract: [docs/api/conventions.md](docs/api/conventions.md)
- Data move: [docs/migration.md](docs/migration.md)
