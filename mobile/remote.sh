#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mac="${TWODUE_MAC:?set it to the SSH host of a Mac with Xcode}"
git ls-files --cached --others --exclude-standard --deduplicate -z \
  | while IFS= read -r -d '' file; do
    if [ -e "$file" ]; then printf '%s\0' "$file"; fi
  done \
  | tar --create --gzip --null --files-from - \
  | ssh "$mac" 'set -e
      rm -rf workspace/incoming && mkdir -p workspace/incoming workspace/twodue
      tar -xz -C workspace/incoming
      rsync --archive --delete --exclude target --exclude node_modules --exclude .local \
        --exclude mobile/results workspace/incoming/ workspace/twodue/
      rm -rf workspace/incoming'
if [ "${1:-}" = build ]; then
  exec ssh "$mac" 'cd workspace/twodue/mobile && xcodebuild build -quiet -project Twodue.xcodeproj \
    -scheme Twodue -destination "generic/platform=iOS Simulator" ONLY_ACTIVE_ARCH=YES'
fi
arguments="$(printf '%q ' "$@")"
exec ssh -o ServerAliveInterval=30 "$mac" "set -e
  cd workspace/twodue
  bash mobile/remote_tools.sh
  . ~/workspace/tools/environment
  ./dev.sh down
  ./dev.sh up
  RUNS=${RUNS:-1} mobile/test.sh $arguments"
