#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -d router/node_modules ]; then
  npm ci --prefix router --no-audit --no-fund --silent
fi
cargo build --workspace --quiet
exec target/debug/workbench "$@"
