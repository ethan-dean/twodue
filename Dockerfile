FROM rust:1.99.1-slim-trixie AS build
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates protobuf-compiler \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /twodue
COPY Cargo.toml Cargo.lock .env.example ./
COPY crates crates
COPY proto proto
COPY docs/api docs/api
COPY router router
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/cache \
    CARGO_TARGET_DIR=/cache cargo build --release --locked --workspace --exclude simulation \
    && mkdir -p target/release \
    && for name in identity todos lists routines workbench end_to_end; do \
        cp "/cache/release/$name" target/release/ || exit 1; \
    done \
    && cp "$(target/release/workbench router)" target/release/hive_router

FROM nats:2.15.3 AS nats

FROM postgres:17.12-trixie AS tested
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates procps \
    && rm -rf /var/lib/apt/lists/*
COPY --from=nats /nats-server /usr/local/bin/nats-server
COPY --from=build --chown=postgres:postgres /twodue /twodue
WORKDIR /twodue
USER postgres
RUN target/release/end_to_end && target/release/end_to_end gate

FROM debian:trixie-20261218-slim AS backend
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home twodue
LABEL application=twodue
ENV MALLOC_ARENA_MAX=1 MALLOC_MMAP_THRESHOLD_=131072 MALLOC_TRIM_THRESHOLD_=131072
WORKDIR /twodue
COPY --from=tested \
    /twodue/target/release/identity \
    /twodue/target/release/todos \
    /twodue/target/release/lists \
    /twodue/target/release/routines \
    /twodue/target/release/hive_router \
    /usr/local/bin/
COPY --from=tested \
    /twodue/router/router.yaml \
    /twodue/router/supergraph.graphql \
    /twodue/router/operations.json \
    router/
USER twodue

FROM node:24.24.0-trixie-slim AS web_build
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web ./
RUN npm run build

FROM caddy:2.11.9-alpine AS caddy

FROM tested AS web_tested
USER root
RUN apt-get update \
    && apt-get install --yes --no-install-recommends chromium \
    && rm -rf /var/lib/apt/lists/*
COPY --from=web_build /usr/local/bin/node /usr/local/bin/node
COPY --from=caddy /usr/bin/caddy /usr/local/bin/caddy
COPY --from=web_build --chown=postgres:postgres /web web
COPY --from=web_build /web/dist /srv
COPY deploy/Caddyfile deploy/Caddyfile
USER postgres
RUN SITE_ADDRESS=http://localhost:5173 ROUTER_ADDRESS=127.0.0.1:4100 \
    node web/end_to_end/main.ts --serve caddy run --config deploy/Caddyfile

FROM caddy AS web
LABEL application=twodue
COPY --from=web_tested /twodue/deploy/Caddyfile /etc/caddy/Caddyfile
COPY --from=web_tested /srv /srv
