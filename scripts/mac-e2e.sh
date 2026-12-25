#!/usr/bin/env bash
# Drives the Swift app through its scenarios, against the real server and databases of their own.
# The terminal needs Accessibility permission: System Settings > Privacy & Security.
# Usage: scripts/mac-e2e.sh [dark] [light] [changes] [editing] [details] [past-days] [goals] [planning] [typing] [keyboard] [knowledge] [crowded] [zoom] [palette] [palette-actions] [palette-questions] [backups] [zen] [extensions] [first-use]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export PATH="$HOME/.cargo/bin:$PATH"
build=(--package-path mac ${LIFEOS_SWIFT_SCRATCH:+--scratch-path "$LIFEOS_SWIFT_SCRATCH"})

docker compose up -d --wait
cargo build -p server
swift build "${build[@]}"
bin=$(swift build "${build[@]}" --show-bin-path)

sql() { docker compose exec -T postgres psql -q -U lifeos -c "$1"; }
scenarios=(${@:-dark light changes editing details past-days goals planning typing keyboard knowledge crowded zoom palette palette-actions palette-questions backups zen extensions first-use})
databases=() logs=$(mktemp -d)
cleanup() {
  for db in "${databases[@]}"; do sql "DROP DATABASE IF EXISTS $db WITH (FORCE)"; done
  rm -r "$logs"
}
trap cleanup EXIT

# Each has its own server, database, and app, so they run at the same time.
# Eight, because a server takes ten connections and Postgres has a hundred.
pids=()
for name in "${scenarios[@]}"; do
  while (($(jobs -rp | wc -l) >= 8)); do sleep 0.2; done
  db="lifeos_mac_e2e_${name//-/_}_$$"
  sql "CREATE DATABASE $db"
  databases+=("$db")
  "$bin/AppScenario" "$name" "$root/target/debug/server" "$bin/LifeOS" \
    "postgres://lifeos:lifeos@127.0.0.1:55432/$db" "$root/artifacts/e2e/mac" >"$logs/$name" 2>&1 &
  pids+=($!)
done
failed=0
for i in "${!pids[@]}"; do
  wait "${pids[$i]}" || failed=1
  cat "$logs/${scenarios[$i]}"
done
exit $failed
