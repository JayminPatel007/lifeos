#!/usr/bin/env bash
# Measures two builds of LifeOS in turns on this Mac, so that the Mac and macOS are the same for both.
# docs/performance/README.md says how to read what it finds.
#
#   scripts/perf.sh compare [version]   before a release: this commit against the last release, or `version`
#   scripts/perf.sh report <version>    after a release: `version` against the one before it.
#                                       Writes docs/performance/<version>.md and .json
#
# PERF_ROUNDS sets how often each build is measured. It is 3 unless set.
# Every database is made for this and dropped. The installed app and its data are not touched.
set -euo pipefail

cd "$(dirname "$0")/.."
source scripts/instance.sh
[[ $instance == prod ]] || die "only releases of prod are kept to compare with"
export PATH="$HOME/.cargo/bin:$PATH"
rounds=${PERF_ROUNDS:-3}
[[ $rounds =~ ^[1-9][0-9]*$ ]] || die "PERF_ROUNDS is a number of rounds, not $rounds"
releases="$support/releases"

usage() { die "usage: scripts/perf.sh compare [version] | report <version>"; }
release() { # <version>
  valid_version "$1"
  [[ -d "$releases/$1/$name.app" ]] || die "there is no release $1 in $releases"
}
commit_of() { git rev-parse --short "v$1^{commit}" 2>/dev/null || die "there is no tag v$1. Run: git fetch --tags"; }
kept() { ls "$releases" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' | sort -V; }

work=$(mktemp -d)
databases=()
sql() { docker compose exec -T postgres psql -q -U lifeos -c "$1" </dev/null; }
cleanup() {
  for db in ${databases[@]+"${databases[@]}"}; do sql "DROP DATABASE IF EXISTS $db WITH (FORCE)" || true; done
  rm -r "$work"
}
trap cleanup EXIT

case ${1:-} in
compare)
  [[ $# -le 2 ]] || usage
  old=${2:-$(kept | tail -1)}
  [[ -n $old ]] || die "there is no release to compare with in $releases"
  release "$old"
  new="this commit"
  new_commit=$(git rev-parse --short HEAD)
  [[ -z $(git status --porcelain -- crates mac proto Cargo.toml Cargo.lock) ]] || new_commit+=" with uncommitted changes"
  ;;
report)
  [[ $# -eq 2 ]] || usage
  new=$2
  release "$new"
  old=$(kept | awk -v new="$new" '$0 == new { print before } { before = $0 }')
  [[ -n $old ]] || die "there is no release before $new to compare with"
  new_commit=$(commit_of "$new")
  ;;
*) usage ;;
esac
old_commit=$(commit_of "$old")

echo "building"
docker compose up -d --wait 2>/dev/null || die "Postgres did not start. Is Docker running?"
if [[ $1 == compare ]]; then
  # Built as a release is, with other names and ports than the installed app.
  LIFEOS_INSTANCE=rehearsal scripts/bundle.sh 0.0.0-perf "$work/new.app" >"$work/build.log" 2>&1 \
    || { tail -40 "$work/build.log" >&2; die "the build failed"; }
  new_app="$work/new.app"
else
  new_app="$releases/$new/$name.app"
fi
old_app="$releases/$old/$name.app"
{
  swift build -c release --package-path mac --product AppScenario
  cargo build --release -p perf
  cargo test --release -p server -p cli --no-run
} >"$work/build.log" 2>&1 || { tail -40 "$work/build.log" >&2; die "the build of the probes failed"; }
scenario="$(swift build -c release --package-path mac --show-bin-path)/AppScenario"

# One round of one build: <old|new> <app> <round>
measure() {
  local out="$work/$1/$3.jsonl" app=$2 server="$2/$helper/Contents/MacOS/lifeos-server" log="$work/$1-$3.log"
  local db="lifeos_perf_${1}_$3_$$" failed=() what
  [[ -x $server ]] || die "there is no server at $server"
  mkdir -p "$work/$1"
  : >"$out"
  export LIFEOS_PERF_OUT=$out LIFEOS_SERVER_BIN=$server LIFEOS_BIN="$app/Contents/Helpers/lifeos"
  cargo test --release -p server --no-fail-fast --test '*_perf' -- --ignored --test-threads=1 >"$log" 2>&1 \
    || failed+=("the server's probes")
  if [[ -x $LIFEOS_BIN ]]; then
    cargo test --release -p cli -- --ignored --test-threads=1 today_perf >>"$log" 2>&1 || failed+=("the command line's probe")
  fi
  # A release from before the app could time itself has no figures for it.
  if grep -q -- '--time-screens' "$app/Contents/MacOS/LifeOS"; then
    sql "CREATE DATABASE $db"
    databases+=("$db")
    if "$scenario" speed "$server" "$app/Contents/MacOS/LifeOS" \
      "postgres://lifeos:lifeos@127.0.0.1:55432/$db" "$work/app-$1-$3" >>"$log" 2>&1; then
      cat "$work/app-$1-$3/app.jsonl" >>"$out"
    else failed+=("the app"); fi
  fi
  [[ ${#failed[@]} -gt 0 ]] || return 0
  # The probes of today can ask for more than an old release has.
  if [[ $1 == old ]]; then
    for what in "${failed[@]}"; do echo "  $old could not run all of $what"; done
  else
    grep -E "panicked|error|FAILED" -A3 "$log" | head -40 >&2
    for what in "${failed[@]}"; do echo "error: $what failed in $new" >&2; done
    exit 1
  fi
}

for ((round = 1; round <= rounds; round++)); do
  echo "round $round of $rounds"
  # Whoever goes first meets a cooler Mac, so they take turns at that too.
  if ((round % 2)); then order=(old new); else order=(new old); fi
  for build in "${order[@]}"; do
    if [[ $build == old ]]; then measure old "$old_app" "$round"; else measure new "$new_app" "$round"; fi
  done
done

cat >"$work/about.json" <<JSON
{
  "date": "$(date +%F)", "mac": "$(sysctl -n machdep.cpu.brand_string)", "macos": "$(sw_vers -productVersion)",
  "old": "$old", "old_commit": "$old_commit", "new": "$new", "new_commit": "$new_commit"
}
JSON
"${CARGO_TARGET_DIR:-target}/release/perf" "$1" "$work"
if [[ $1 == report ]]; then
  cp "$work/report.md" "docs/performance/$new.md"
  cp "$work/report.json" "docs/performance/$new.json"
  echo "wrote docs/performance/$new.md. Commit it with its .json"
fi
