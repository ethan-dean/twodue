#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
for directory in router web; do
  if [ ! -d "$directory/node_modules" ]; then
    npm ci --prefix "$directory" --no-audit --no-fund --silent
  fi
done
cargo build --workspace --quiet
exec target/debug/workbench "$@"
