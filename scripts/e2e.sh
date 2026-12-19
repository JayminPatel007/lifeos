#!/usr/bin/env bash
# Runs one end-to-end scenario against the real stack and lists its screenshots.
# Usage: scripts/e2e.sh <scenario>, where <scenario> names crates/e2e/tests/<scenario>.rs
set -euo pipefail

if [[ $# -ne 1 ]]; then
	echo "usage: scripts/e2e.sh <scenario>" >&2
	exit 2
fi
scenario=$1
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export PATH="$HOME/.cargo/bin:$PATH"

docker compose up -d --wait
cargo build -p server
export LIFEOS_SERVER_BIN="$root/target/debug/server"
cargo test -p e2e --test "$scenario"

echo "screenshots:"
ls -1 "$root/artifacts/e2e/$scenario"/*.png
