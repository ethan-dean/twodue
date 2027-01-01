#!/usr/bin/env bash
set -euo pipefail
tools="$HOME/workspace/tools"
export RUSTUP_HOME="$tools/rustup" CARGO_HOME="$tools/cargo"
mkdir -p "$tools"
cd "$tools"
unpacked() {
  local name="$1" sum="$2" address="$3"
  if [ -d "$name" ]; then return; fi
  rm -rf "$name.part" download
  curl --silent --show-error --fail --location --retry 3 --output download "$address"
  echo "$sum  download" | shasum --algorithm 256 --check --status || {
    echo "$name does not match its checksum" >&2
    exit 1
  }
  mkdir "$name.part"
  case "$address" in
    *.zip) ditto -x -k download "$name.part" ;;
    *) tar -xzf download -C "$name.part" ;;
  esac
  rm download
  mv "$name.part" "$name"
}
unpacked postgres-17.12 d63c6ff9251ed4bcb5742a8fcf5b23b64deaa1946f4164c411a5fb03d0c44380 \
  https://get.enterprisedb.com/postgresql/postgresql-17.12-1-osx-binaries.zip
unpacked nats-2.15.3 a7e25e32247024449e32dcb7129ff416dca3a2cd569fe3c205603ecf8fe5f810 \
  https://github.com/nats-io/nats-server/releases/download/v2.15.3/nats-server-v2.15.3-darwin-arm64.tar.gz
unpacked node-24.22.3 ff6e17d4874b76d272212b908cc020d6e815fba5a6c7eaaa06add725840307fd \
  https://nodejs.org/dist/v24.22.3/node-v24.22.3-darwin-arm64.tar.gz
unpacked protoc-36.2 9cd98a532c5c5e0c4161314de0225de27e4c8a323917b6ea7b1b714d3ae23466 \
  https://github.com/protocolbuffers/protobuf/releases/download/v36.2/protoc-36.2-osx-aarch_64.zip
if [ ! -x "$CARGO_HOME/bin/cargo" ]; then
  curl --silent --show-error --fail https://sh.rustup.rs \
    | sh -s -- -y --quiet --no-modify-path --profile minimal --default-toolchain 1.99.1
fi
cat > environment <<SETTINGS
export RUSTUP_HOME="$RUSTUP_HOME" CARGO_HOME="$CARGO_HOME"
export PATH="$CARGO_HOME/bin:$tools/postgres-17.12/pgsql/bin:\$PATH"
export PATH="$tools/nats-2.15.3/nats-server-v2.15.3-darwin-arm64:\$PATH"
export PATH="$tools/node-24.22.3/node-v24.22.3-darwin-arm64/bin:$tools/protoc-36.2/bin:\$PATH"
SETTINGS
