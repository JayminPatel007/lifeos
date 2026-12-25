#!/usr/bin/env bash
# Lets an agent use the Mac app, or the lifeos command, one step at a time, for the user-test skill.
# Each session has its own app, server, and database, so sessions run side by side and
# touch neither the development nor the installed data.
#
#   scripts/user-test.sh setup                     check this Mac, build, and print a new run's name
#   scripts/user-test.sh open <run>/<name> [empty] [life=<life>] [later=<days>] [light] [terminal] [agent]
#                                                  start a session. It has the sample life, on the day that
#                                                  life is written for, in the dark theme, unless told otherwise.
#                                                  life=crowded has more to do than hours, and life=long nine
#                                                  months of history. A terminal session has the lifeos command
#                                                  and no window. An agent session is a terminal in which --prod
#                                                  means the session, so that the lifeos skill works as written
#   scripts/user-test.sh help                      the commands for using the app
#   scripts/user-test.sh close <run>[/<name>]      stop the sessions and drop their databases
#   scripts/user-test.sh publish <run> <name>/<number>...
#                                                  push screenshots to GitHub, and print their addresses
#
# Screenshots and a log of every step stay in artifacts/user-test/<run>/<name>/.
# USER_TEST_ACTIONS sets how many actions a session allows. It is 60 unless set.
set -euo pipefail

usage() {
  cat <<'HELP'
scripts/user-test.sh <command> <run>/<name> [arguments]

  look                          what is on the window now
  press "<name>" [number]       press a button. The number picks one of several with the same name
  fill "<field>" "<text>" [number]
                                replace a field's text. Press return, or a button, to save it
  type "<text>"                 type on the keyboard, into whatever has the focus
  key <key>                     press a key: return, tab, space, escape, delete, up, down, left, right,
                                or a shortcut such as cmd+n or cmd+shift+l
  scroll down|up|left|right [area]
  reopen                        quit the app and open it again
  next-day                      quit the app and open it the next morning
  skip <days>                   the same, that many days later, up to 28

Every command prints a screenshot's path, then what can be named on the window. An action is a
press, fill, type, key, or scroll. Hovering, dragging, and clicking at a point are not possible.

In a terminal session there is no window, and these are the only commands:

  run <arguments>               run lifeos with these arguments, such as: run <run>/<name> --help
  next-day                      go on to the next morning
  skip <days>                   go on that many days, up to 28

It prints what lifeos printed, and its exit code. Each run is an action.
HELP
}
die() { echo "error: $*" >&2; exit 1; }

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
root=$PWD
runs="$root/artifacts/user-test"
command=${1:-help}

sql() { docker compose exec -T postgres psql -q -U lifeos -c "$1" </dev/null; }

setup() {
  docker info >/dev/null 2>&1 || die "Docker is not running. Start Docker Desktop."
  {
    docker compose up -d --wait
    cargo build -p server
    swift build --package-path mac
    [[ ! -d crates/cli ]] || cargo build -p cli
  } >&2
  local bin run
  bin=$(swift build --package-path mac --show-bin-path)
  "$bin/AppSession" check
  run=$(date +%Y%m%d-%H%M%S)
  mkdir -p "$runs/$run"
  # A copy, so that a build during the run changes nothing.
  mkdir "$runs/$run/.bin"
  cp "${CARGO_TARGET_DIR:-$root/target}/debug/server" "$bin/LifeOS" "$bin/AppSession" "$runs/$run/.bin/"
  cp -R "$bin"/*.bundle "$runs/$run/.bin/"
  # In a folder of its own: where file names ignore case, lifeos would overwrite LifeOS.
  if [[ -d crates/cli ]]; then
    mkdir "$runs/$run/.bin/cli"
    cp "${CARGO_TARGET_DIR:-$root/target}/debug/lifeos" "$runs/$run/.bin/cli/"
  fi
  {
    echo "commit $(git rev-parse HEAD)"
    [[ -z $(git status --porcelain -- mac crates proto Cargo.toml Cargo.lock) ]] || echo "with uncommitted changes"
  } >"$runs/$run/version"
  echo "$run"
}

is_ours() { # <pid file> <program>
  [[ -f $1 ]] && [[ $(ps -o command= -p "$(cat "$1")" 2>/dev/null) == "$2"* ]]
}
stop() { # <pid file> <program>
  if is_ours "$1" "$2"; then
    local pid
    pid=$(cat "$1")
    kill "$pid"
    for _ in $(seq 50); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
    if is_ours "$1" "$2"; then kill -9 "$pid"; fi
  fi
  rm -f "$1"
}

start_app() {
  nohup "$bin/LifeOS" --server "127.0.0.1:$(cat "$dir/port")" --today "$(cat "$dir/today")" --theme "$(cat "$dir/theme")" \
    --extensions "$dir/extensions.plist" --background --snapshot "$dir/snapshot.png" </dev/null >>"$dir/app.log" 2>&1 &
  echo $! >"$dir/app.pid"
  # The first screen loads from the server.
  sleep 1.5
}

is_terminal() { [[ -f $dir/terminal ]]; }
today_line() { echo "$(date -j -f %Y-%m-%d "$(cat "$dir/today")" '+%A, %e %B %Y'), action $(cat "$dir/actions.count") of ${USER_TEST_ACTIONS:-60}"; }

look() {
  local count shot
  is_ours "$dir/app.pid" "$bin/LifeOS" || die "the app is not running. If you did not close it, it crashed: note what you did last. Then use reopen."
  count=$(($(cat "$dir/shots.count") + 1))
  echo "$count" >"$dir/shots.count"
  shot="$dir/shots/$(printf %03d "$count").png"
  echo "    shot $(basename "$shot")" >>"$dir/log.txt"
  today_line
  echo "screenshot: $shot"
  "$bin/AppSession" "$(cat "$dir/app.pid")" "$dir/snapshot.png" look "$shot"
}

advance() { # <days>
  [[ $1 =~ ^[1-9][0-9]?$ ]] && (($1 <= 28)) || die "skip takes a number of days, from 1 to 28"
  date -j -v+"$1"d -f %Y-%m-%d "$(cat "$dir/today")" +%Y-%m-%d >"$dir/today.new"
  mv "$dir/today.new" "$dir/today"
}

run_cli() { # <arguments>
  local count word output code=0 words=()
  count=$(cat "$dir/actions.count")
  ((count < ${USER_TEST_ACTIONS:-60})) || die "that was the last action. Write your report."
  # The session chooses its server and its day, so nothing can reach the user's own data.
  for word in "$@"; do
    [[ $word != --prod || ! -f $dir/agent ]] || continue
    words+=("$word")
    case $word in
    --prod | --dev | --server | --server=* | --today | --today=*)
      die "leave out ${word%%=*}. This session has its own server and day." ;;
    esac
  done
  echo $((count + 1)) >"$dir/actions.count"
  { printf '%s' "$((count + 1)). lifeos"; [[ $# -eq 0 ]] || printf ' "%s"' "$@"; echo; } >>"$dir/log.txt"
  output=$(LIFEOS_UNDO_DIR="$dir/undo" "$bin/cli/lifeos" --server "127.0.0.1:$(cat "$dir/port")" --today "$(cat "$dir/today")" ${words[@]+"${words[@]}"} </dev/null 2>&1) || code=$?
  { [[ -z $output ]] || sed 's/^/    /' <<<"$output"; echo "    exit $code"; } >>"$dir/log.txt"
  today_line
  [[ -z $output ]] || printf '%s\n' "$output"
  echo "exit $code"
}

open_session() { # [empty] [life=<life>] [later=<days>] [light] [terminal] [agent]
  local word life=month later=0 theme=dark terminal="" agent=""
  for word in "$@"; do
    case $word in
    empty) life="" ;;
    life=month | life=crowded | life=long) life=${word#life=} ;;
    life=*) die "life= takes month, crowded, or long" ;;
    light) theme=light ;;
    terminal) terminal=yes ;;
    agent) terminal=yes agent=yes ;;
    later=*)
      later=${word#later=}
      [[ $later =~ ^[0-9]{1,3}$ ]] || die "later= takes a number of days"
      ;;
    *) die "open does not know “${word}”" ;;
    esac
  done
  [[ ! -e $dir ]] || die "$session exists already"
  [[ -d $bin ]] || die "there is no run ${session%%/*}. Run setup first."
  [[ -z $terminal || -x $bin/cli/lifeos ]] || die "this checkout has no lifeos command, so there is no terminal session. See issue #157."
  mkdir -p "$dir/shots"
  [[ -z $terminal ]] || touch "$dir/terminal"
  [[ -z $agent ]] || touch "$dir/agent"
  db="lifeos_user_test_$(echo "$session" | tr -- '-/' '__')"
  sql "CREATE DATABASE $db"
  echo "$db" >"$dir/database"
  echo 0 >"$dir/shots.count"
  echo 0 >"$dir/actions.count"
  # The sample life is written around this day.
  echo 2027-01-28 >"$dir/today"
  echo "$theme" >"$dir/theme"
  DATABASE_URL="postgres://lifeos:lifeos@127.0.0.1:55432/$db" \
    nohup "$bin/server" serve --addr 127.0.0.1:0 </dev/null >"$dir/server.log" 2>&1 &
  echo $! >"$dir/server.pid"
  local port=""
  for _ in $(seq 100); do
    port=$(sed -nE 's/.*127\.0\.0\.1:([0-9]+).*/\1/p' "$dir/server.log" | head -1)
    [[ -z $port ]] || break
    sleep 0.1
  done
  [[ -n $port ]] || die "the server did not start: $(cat "$dir/server.log")"
  echo "$port" >"$dir/port"
  [[ -z $life ]] || "$bin/AppSession" seed "$port" "$(cat "$dir/today")" "$life"
  date -j -v+"$later"d -f %Y-%m-%d "$(cat "$dir/today")" +%Y-%m-%d >"$dir/today.new"
  mv "$dir/today.new" "$dir/today"
  echo "open${*:+ $*}" >"$dir/log.txt"
  if is_terminal; then
    today_line
    echo "lifeos is installed. Use it with: scripts/user-test.sh run $session <arguments>"
    return
  fi
  start_app
  look
}

close_session() {
  stop "$dir/app.pid" "$bin/LifeOS"
  stop "$dir/server.pid" "$bin/server"
  if [[ -f $dir/database ]]; then
    sql "DROP DATABASE IF EXISTS $(cat "$dir/database") WITH (FORCE)"
    rm "$dir/database"
  fi
}

# Adds to a branch of its own that never merges, without touching this checkout.
publish() { # <name>/<number>...
  local remote=${USER_TEST_REMOTE:-origin} branch=user-test-screenshots repo index parent="" tree new shot file paths=()
  repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
  index=$(mktemp -d)
  export GIT_INDEX_FILE="$index/index"
  if git fetch -q "$remote" "refs/heads/$branch" 2>/dev/null; then
    parent=$(git rev-parse FETCH_HEAD)
    git read-tree "$parent"
  fi
  for shot in "$@"; do
    [[ $shot =~ ^[a-z0-9-]+/[0-9]{3}$ ]] || die "name a screenshot as <name>/<number>, such as daily-user/007"
    file="$dir/${shot%/*}/shots/${shot#*/}.png"
    [[ -f $file ]] || die "there is no $file"
    paths+=("$session/${shot/\//-}.png")
    git update-index --add --cacheinfo "100644,$(git hash-object -w "$file"),${paths[${#paths[@]} - 1]}"
  done
  tree=$(git write-tree)
  new=$(git commit-tree "$tree" ${parent:+-p "$parent"} -m "Add the screenshots of user test $session")
  unset GIT_INDEX_FILE
  rm -r "$index"
  git push -q "$remote" "$new:refs/heads/$branch"
  for file in "${paths[@]}"; do echo "https://raw.githubusercontent.com/$repo/$branch/$file"; done
}

case $command in
help | --help) usage; exit ;;
setup) setup; exit ;;
esac

session=${2:-}
[[ $session =~ ^[0-9]+-[0-9]+(/[a-z0-9-]+)?$ ]] || die "name a session as <run>/<name>, in small letters"
bin="$runs/${session%%/*}/.bin"
dir="$runs/$session"
shift 2

if [[ $command == close ]]; then
  [[ -d $dir ]] || die "there is no $session"
  if [[ $session == */* ]]; then close_session; else
    for dir in "$runs/$session"/*/; do
      dir=${dir%/}
      [[ ! -d $dir ]] || close_session
    done
    rm -rf "$bin"
  fi
  exit
fi
if [[ $command == publish ]]; then
  [[ -d $dir && $session != */* && $# -gt 0 ]] || die "usage: scripts/user-test.sh publish <run> <name>/<number>..."
  publish "$@"
  exit
fi
[[ $session == */* ]] || die "name a session as <run>/<name>"
if [[ $command == open ]]; then open_session "$@"; exit; fi
[[ -f $dir/port && -f $dir/database ]] || die "$session is not open"

if is_terminal; then
  case $command in
  run) run_cli "$@" ;;
  next-day | skip)
    if [[ $command == skip ]]; then advance "${1:-}"; else advance 1; fi
    echo "$command${1:+ $1}" >>"$dir/log.txt"
    today_line
    ;;
  *) die "$session is a terminal, with no window. It has run, next-day, and skip." ;;
  esac
  exit
fi

case $command in
look) look ;;
run) die "$session is a window, with no terminal" ;;
reopen | next-day | skip)
  case $command in
  next-day) advance 1 ;;
  skip) advance "${1:-}" ;;
  esac
  stop "$dir/app.pid" "$bin/LifeOS"
  echo "$command${1:+ $1}" >>"$dir/log.txt"
  start_app
  look
  ;;
press | fill | type | key | scroll)
  count=$(cat "$dir/actions.count")
  ((count < ${USER_TEST_ACTIONS:-60})) || die "that was the last action. Write your report."
  is_ours "$dir/app.pid" "$bin/LifeOS" || look
  echo $((count + 1)) >"$dir/actions.count"
  { printf '%s' "$((count + 1)). $command"; printf ' "%s"' "$@"; echo; } >>"$dir/log.txt"
  if ! output=$("$bin/AppSession" "$(cat "$dir/app.pid")" "$dir/snapshot.png" "$command" "$@" 2>&1); then
    echo "    $output" >>"$dir/log.txt"
    echo "$output" >&2
    exit 1
  fi
  [[ -z $output ]] || { echo "    $output" >>"$dir/log.txt"; echo "$output"; }
  # Lets the change save and the window draw it.
  sleep 0.5
  look
  ;;
*) usage >&2; exit 2 ;;
esac
