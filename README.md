# twodue

Rust rewrite of the todue backend.

```
./dev.sh up      build and start everything on ports 4100 to 4113
./dev.sh down    stop it
./dev.sh check   formatting, lints and repo rules
```

Needs Rust, a C compiler, protoc, PostgreSQL, NATS server and Node on the path.

- Rules: [CLAUDE.md](CLAUDE.md)
- Plan: [docs/plan.md](docs/plan.md)
- Architecture: [docs/architecture.md](docs/architecture.md)
- API contract: [docs/api/conventions.md](docs/api/conventions.md)
- Data move: [docs/migration.md](docs/migration.md)
