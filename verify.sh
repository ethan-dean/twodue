#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
./dev.sh check
cargo build --release --workspace --quiet
target/debug/simulation
target/debug/simulation new 20000
target/release/end_to_end
target/release/end_to_end gate
echo "every suite passed"
