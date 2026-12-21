#!/usr/bin/env bash
# Runs the Swift app's Day scenario against the real server, on a database of its own.
# The terminal needs Accessibility permission: System Settings > Privacy & Security.
# Usage: scripts/mac-e2e.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export PATH="$HOME/.cargo/bin:$PATH"
build=(--package-path mac ${LIFEOS_SWIFT_SCRATCH:+--scratch-path "$LIFEOS_SWIFT_SCRATCH"})

docker compose up -d --wait
cargo build -p server
swift build "${build[@]}"
bin=$(swift build "${build[@]}" --show-bin-path)

db="lifeos_mac_e2e_$$"
sql() { docker compose exec -T postgres psql -q -U lifeos -c "$1"; }
sql "CREATE DATABASE $db"
trap 'sql "DROP DATABASE $db WITH (FORCE)"' EXIT
export DATABASE_URL="postgres://lifeos:lifeos@127.0.0.1:55432/$db"
"$bin/DayScenario" "$root/target/debug/server" "$bin/LifeOS" "$root/artifacts/e2e/mac-day"
