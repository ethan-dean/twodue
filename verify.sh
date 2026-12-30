#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [ -z "${CHROMIUM:-}" ] && ! command -v chromium >/dev/null; then
  echo "chromium is not on the path and CHROMIUM is not set" >&2
  exit 1
fi
./dev.sh check
cargo build --release --workspace --quiet
target/debug/simulation
target/debug/simulation new 20000
target/release/end_to_end
target/release/end_to_end gate
npm run --silent build --prefix web
npm run --silent end_to_end --prefix web
echo "every suite passed"
