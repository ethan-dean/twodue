#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [ "$#" -ne 1 ]; then
  echo "usage: ./deploy.sh USER@HOST" >&2
  exit 2
fi
server="$1"
if [ -n "$(git status --porcelain)" ]; then
  echo "commit or stash your changes first" >&2
  exit 1
fi
tag="$(git rev-parse --short=12 HEAD)"
if [ "$(ssh "$server" uname -m)" != "$(uname -m)" ]; then
  echo "the server has another processor type, build there: see docs/architecture.md" >&2
  exit 1
fi
ssh "$server" "mkdir -p twodue/deploy"
scp -q compose.yaml "$server:twodue/compose.yaml"
scp -q deploy/prepare.sh deploy/.env.example "$server:twodue/deploy/"
ssh "$server" "twodue/deploy/prepare.sh"
docker build --target backend --tag "twodue/backend:$tag" .
docker build --target web --tag "twodue/web:$tag" .
docker save "twodue/backend:$tag" "twodue/web:$tag" | gzip | ssh "$server" docker load
ssh "$server" "twodue/deploy/prepare.sh $tag && cd twodue && docker compose up --detach --wait"
ssh "$server" "docker image prune --all --force --filter label=application=twodue --filter until=720h"
echo "deployed $tag"
