#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
server="${TWODUE_SERVER:-http://127.0.0.1:4100}"
open_server="${TWODUE_OPEN_SERVER:-http://127.0.0.1:4114}"
mailbox="${TWODUE_MAILBOX:-http://127.0.0.1:4112}"
if ! curl --silent --fail --max-time 5 --retry 10 --retry-delay 1 --retry-all-errors \
  --output /dev/null \
  --header "Content-Type: application/json" --data '{"query":"{ __typename }"}' \
  "$open_server/graphql"; then
  echo "no backend answers at $open_server" >&2
  exit 1
fi
if ! curl --silent --fail --max-time 5 --output /dev/null "$mailbox/emails?to=nobody"; then
  echo "no mailbox answers at $mailbox" >&2
  exit 1
fi
phone="$(xcrun simctl list devices available \
  | sed -nE 's/^ +iPhone.*\(([0-9A-F-]{36})\).*/\1/p' | tail -1)"
if [ -z "$phone" ]; then
  echo "no iPhone simulator is installed" >&2
  exit 1
fi
only=()
for name in "$@"; do
  only+=("-only-testing:TwodueUITests/$name")
done
mkdir -p results
result="results/$(date +%Y%m%d-%H%M%S).xcresult"
echo "results and screenshots: mobile/$result"
export TEST_RUNNER_TWODUE_SERVER="$server" TEST_RUNNER_TWODUE_MAILBOX="$mailbox"
export TEST_RUNNER_TWODUE_OPEN_SERVER="$open_server"
repeated=()
if [ "${RUNS:-1}" -gt 1 ]; then
  repeated=(-test-iterations "$RUNS")
fi
xcodebuild test -project Twodue.xcodeproj -scheme Twodue \
  -destination "id=$phone" -resultBundlePath "$result" \
  ${repeated[@]+"${repeated[@]}"} ${only[@]+"${only[@]}"} 2>&1 \
  | grep --line-buffered -E "^Test (Case|Suite).*(passed|failed)|error:|^\*\*"
