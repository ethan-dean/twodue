#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v swift >/dev/null; then
  exec docker run --rm -v "$PWD:/mobile" swift:6.4.4-trixie /mobile/check.sh
fi
swift format lint --recursive --strict --configuration .swift-format .
swift build --package-path TwodueKit --scratch-path .build -Xswiftc -warnings-as-errors
