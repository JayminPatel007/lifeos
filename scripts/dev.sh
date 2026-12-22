#!/usr/bin/env bash
# Runs the development app: this checkout's server and client, on the development database.
# Quit the app to stop the server. Arguments go to the app, as in scripts/dev.sh --theme light.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
docker compose up -d --wait
cargo build -p server &
server_build=$!
swift build --package-path mac --product LifeOS
wait $server_build

DATABASE_URL=postgres://lifeos:lifeos@127.0.0.1:55432/lifeos \
  "${CARGO_TARGET_DIR:-target}/debug/server" serve --addr 127.0.0.1:50051 &
server=$!
trap 'kill $server 2>/dev/null; wait $server' EXIT
sleep 1
kill -0 $server 2>/dev/null || exit 1
"$(swift build --package-path mac --show-bin-path)/LifeOS" "$@"
