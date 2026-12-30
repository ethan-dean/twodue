#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
mkdir -p secrets
if [ ! -f secrets/signing_key.pem ]; then
  openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out secrets/new_key.pem
  chmod 444 secrets/new_key.pem
  mv secrets/new_key.pem secrets/signing_key.pem
fi
if [ ! -f .env ]; then
  password="$(openssl rand -hex 24)"
  sed "s/^POSTGRES_PASSWORD=.*/POSTGRES_PASSWORD=$password/" deploy/.env.example > .env
fi
if [ "$#" -eq 1 ]; then
  sed -i "s/^TWODUE_TAG=.*/TWODUE_TAG=$1/" .env
fi
if grep -q '^RESEND_API_KEY=$' .env; then
  echo "set RESEND_API_KEY and check the other values in $PWD/.env, then run this again" >&2
  exit 1
fi
TWODUE_TAG="${1:-unset}" docker compose config --quiet
