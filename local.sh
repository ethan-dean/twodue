#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
settings=.local/docker/env
key=.local/docker/signing_key.pem
if [ ! -f "$settings" ]; then
  mkdir -p .local/docker
  docker run --rm postgres:17.12-trixie \
    openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 > "$key"
  chmod 444 "$key"
  cat > "$settings" <<SETTINGS
TWODUE_TAG=local
POSTGRES_PASSWORD=local
RESEND_API_KEY=local
RESEND_URL=http://mailbox:4112
EMAIL_FROM="ToDue <noreply@ethandean.dev>"
APP_URL=http://localhost:8080
SITE_ADDRESS=:80
HTTP_BIND=127.0.0.1:8080
HTTPS_BIND=127.0.0.1:8443
SETTINGS
fi
compose() {
  docker compose --project-name twodue_local --env-file "$settings" \
    --file compose.yaml --file compose.local.yaml "$@"
}
case "${1:-}" in
  up)
    compose build
    compose up --detach --wait
    echo "site    http://localhost:8080"
    echo "emails  ./local.sh link EMAIL"
    ;;
  link)
    curl --silent --fail --get --data-urlencode "to=${2:?an email address}" \
      http://127.0.0.1:8025/emails | grep -oE 'http://localhost:8080/[a-z-]+\?token=[0-9A-Za-z_-]+' | uniq
    ;;
  down) compose down ;;
  erase) compose down --volumes ;;
  *)
    echo "usage: ./local.sh up | link EMAIL | down | erase" >&2
    exit 2
    ;;
esac
