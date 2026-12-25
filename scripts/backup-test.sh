#!/usr/bin/env bash
# Tests scripts/backup.sh on a Postgres of its own, which it removes at the end.
#
# Usage: scripts/backup-test.sh [backup.sh]    such as the copy inside an app
#
# LIFEOS_SERVER_BIN and LIFEOS_BIN name another server and another lifeos than this checkout's.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
backup_sh=${1:-scripts/backup.sh}
build="${CARGO_TARGET_DIR:-target}/debug"
[[ -n ${LIFEOS_SERVER_BIN:-} && -n ${LIFEOS_BIN:-} ]] || cargo build -q -p server -p cli
server_bin=${LIFEOS_SERVER_BIN:-$build/server} lifeos_bin=${LIFEOS_BIN:-$build/lifeos}

work=$(mktemp -d)
export LIFEOS_COMPOSE_PROJECT="lifeos-backup-test-$$" LIFEOS_COMPOSE_FILE="$PWD/compose.yaml" LIFEOS_DB_PORT=0
export LIFEOS_UNDO_DIR="$work/undo"
server_pid='' server_addr=127.0.0.1:0

compose() { docker compose --progress quiet -p "$LIFEOS_COMPOSE_PROJECT" -f "$LIFEOS_COMPOSE_FILE" "$@"; }
sql() { compose exec -T postgres psql -qAt -v ON_ERROR_STOP=1 -U lifeos -d "$1" -c "$2" </dev/null; }
dump() { compose exec -T postgres pg_dump -Fc -U lifeos "$1" </dev/null >"$2"; }
failed() { echo "FAILED: $*" >&2; exit 1; }
passed() { echo "ok  $*"; }

stop_server() {
  [[ -n $server_pid ]] || return 0
  kill "$server_pid" 2>/dev/null || true
  wait "$server_pid" 2>/dev/null || true
  server_pid=
}
# Docker chooses the first port, and the server keeps it: lifeos has one undo file per address.
start_server() {
  : >"$work/server.log"
  DATABASE_URL="postgres://lifeos:lifeos@127.0.0.1:$LIFEOS_DB_PORT/lifeos" \
    "$server_bin" serve --addr "$server_addr" >"$work/server.log" 2>&1 &
  server_pid=$!
  for _ in $(seq 100); do
    server_addr=$(grep -oE '127\.0\.0\.1:[0-9]+' "$work/server.log" | head -1) && return 0
    sleep 0.1
  done
  failed "the server did not start: $(cat "$work/server.log")"
}
cleanup() {
  stop_server
  compose down -v || echo "warning: $LIFEOS_COMPOSE_PROJECT is still there" >&2
  rm -r "$work"
}
trap cleanup EXIT

# Every command takes a Monday as today.
lifeos() { "$lifeos_bin" "$@" --server "$server_addr" --today 2027-01-11; }
new_id() { uuidgen | tr '[:upper:]' '[:lower:]'; }
save() { "$backup_sh" save "$work/backups" "$1"; }
restore() { "$backup_sh" restore "$1" "$server_bin" 2>"$work/stderr" || failed "$1 was not restored: $(cat "$work/stderr")"; }
# All the data of the live database, as text. pg_dump writes a random key in its restrict lines.
data() { compose exec -T postgres pg_dump --data-only -U lifeos lifeos </dev/null | grep -vE '^\\(un)?restrict ' >"$work/$1"; }
same() { cmp -s "$work/$1" "$work/$2"; }

refuses() { # <file> <words of the error>
  local code=0 last
  data before
  "$backup_sh" restore "$1" "$server_bin" 2>"$work/stderr" || code=$?
  last=$(tail -1 "$work/stderr")
  [[ $code -eq 1 ]] || failed "restoring $1 exits with $code"
  [[ $last == "error: "*"$2"* ]] || failed "restoring $1 says: $last"
  data after
  same before after || failed "restoring $1 changed the data"
  passed "refused, and nothing changed: $(basename "$1")"
}

compose up -d --wait
LIFEOS_DB_PORT=$(compose port postgres 5432)
LIFEOS_DB_PORT=${LIFEOS_DB_PORT##*:}

start_server
aspiration=$(new_id) goal=$(new_id) action=$(new_id) sleep=$(new_id)
{
  lifeos aspiration create "Health that lasts" --why "To be there for the “kids” – für später" --id "$aspiration"
  lifeos goal create "Run a 10K" --aspiration "$aspiration" --target 2027-06-30 --id "$goal"
  lifeos goal status "$goal" active
  lifeos action add "Buy running shoes" --note "Size 43, 'wide'; \\. and a tab	here" --id "$action"
  lifeos tracker create Sleep --kind number --unit h --decimals 1 --id "$sleep"
  lifeos tracker record "$sleep" 7.5
  lifeos day reflect --reflection "$(printf 'Two\nlines')"
  lifeos principles edit --text "Less, but better"
  lifeos duo-cycle create --start 2027-03-15 --priority "Run three times a week"
} >/dev/null
data old
old=$(save manual)
[[ $(stat -f %Lp "$old") == 600 ]] || failed "$old can be read by others"
[[ $(ls "$work/backups") == "$(basename "$old")" ]] || failed "save left more than $old"
lifeos action complete "$action" >/dev/null
lifeos action add "Return the shoes" >/dev/null
data new
! same old new || failed "the changes are not in the data"
stop_server
new=$(save before-restore)
restore "$old"
data now
same old now || failed "the restored data is not what was saved"
restore "$new"
data now
same new now || failed "the before-restore backup does not bring the changes back"
passed "a restore brings back what was saved, and the other backup what came after"

wrote=0
save twice >"$work/one" 2>/dev/null & one=$!
save twice >"$work/two" 2>/dev/null & two=$!
for pid in $one $two; do if wait $pid; then wrote=$((wrote + 1)); fi; done
[[ $wrote -ge 1 && $(ls "$work/backups" | grep -c 'twice.dump$') -eq $wrote ]] || failed "$wrote saves at once wrote $(ls "$work/backups")"
passed "of two saves at once, none writes over the other"

size=$(stat -f %z "$old")
head -c $((size * 60 / 100)) "$old" >"$work/cut to 60%.dump"
head -c $((size * 99 / 100)) "$old" >"$work/cut to 99%.dump"
echo "Buy milk" >"$work/text.txt"
sql postgres "CREATE DATABASE other"
sql other "CREATE TABLE songs (title text); INSERT INTO songs VALUES ('Clocks')"
dump other "$work/another database.dump"
sql postgres "CREATE DATABASE later TEMPLATE lifeos"
sql later "INSERT INTO _sqlx_migrations SELECT 9999, 'later', now(), true, checksum, 1 FROM _sqlx_migrations LIMIT 1"
dump later "$work/newer LifeOS.dump"
refuses "$work/cut to 60%.dump" "is damaged, or it is not a backup"
refuses "$work/cut to 99%.dump" "is damaged, or it is not a backup"
refuses "$work/text.txt" "is damaged, or it is not a backup"
refuses "$work/another database.dump" "is not a backup of LifeOS"
refuses "$work/newer LifeOS.dump" "Update LifeOS first"
[[ -z $(sql postgres "SELECT datname FROM pg_database WHERE datname LIKE 'lifeos\_%'") ]] || failed "a refused file is still loaded"

# The database as LifeOS 1.0.0 made it, with the rows that sqlx keeps about each migration.
newest=$(sql lifeos "SELECT max(version) FROM _sqlx_migrations")
sql postgres "CREATE DATABASE early"
sql early "CREATE TABLE _sqlx_migrations (version bigint PRIMARY KEY, description text NOT NULL,
  installed_on timestamptz NOT NULL DEFAULT now(), success boolean NOT NULL, checksum bytea NOT NULL, execution_time bigint NOT NULL)"
for file in crates/server/migrations/00{0[1-9],1[0-5]}_*.sql; do
  name=$(basename "$file" .sql)
  compose exec -T postgres psql -q -v ON_ERROR_STOP=1 -U lifeos -d early <"$file" >/dev/null
  sql early "INSERT INTO _sqlx_migrations VALUES
    ($((10#${name%%_*})), '${name#*_}', now(), true, decode('$(shasum -a 384 "$file" | cut -d' ' -f1)', 'hex'), 1)"
done
sql early "INSERT INTO actions (id, title, do_date, priority) VALUES ('$action', 'Written in 1.0.0', '2027-01-11', 'p2')"
dump early "$work/early.dump"
restore "$work/early.dump"
[[ $(sql lifeos "SELECT max(version) FROM _sqlx_migrations") == "$newest" ]] || failed "the early backup is not at version $newest"
start_server
lifeos action show "$action" | grep -q "Written in 1.0.0" || failed "the early backup lost its Action"
stop_server
passed "a backup from version 15 is at version $newest"

# In place of docker and the server, a program that does the step. At one step it sends KILL after it, or TERM during it.
mkdir "$work/bin"
cat >"$work/bin/docker" <<'SH'
#!/usr/bin/env bash
code=0 step=$(($(wc -l <"$STEPS") + 1))
stop() { [[ $step -ne $STOP_AT ]] || kill "-$SIGNAL" -- "$(cat "$VICTIM")"; }
[[ $SIGNAL != TERM ]] || (sleep 0.05 && stop) &
"$REAL" "$@" || code=$?
echo >>"$STEPS"
[[ $SIGNAL != KILL ]] || stop
exit $code
SH
sed 's/"\$REAL"/"$REAL_SERVER"/' "$work/bin/docker" >"$work/bin/server"
chmod +x "$work/bin/docker" "$work/bin/server"
export REAL REAL_SERVER=$server_bin STEPS="$work/steps" SIGNAL=KILL VICTIM="$work/pid"
REAL=$(command -v docker)
restore "$new"
stayed=0 swapped=0
for ((step = 1; ; step++)); do
  : >"$STEPS"
  code=0
  # In a subshell of its own, whose "Killed" message goes nowhere.
  (
    STOP_AT=$step PATH="$work/bin:$PATH" \
      bash -c 'echo $$ >"$VICTIM"; exec "$@"' - "$backup_sh" restore "$old" "$work/bin/server"
    exit $?
  ) >/dev/null 2>&1 || code=$?
  [[ $code -ne 0 ]] || break
  [[ $code -eq 137 ]] || failed "the restore to kill after step $step exits with $code"
  data now
  if same new now; then stayed=$((stayed + 1))
  elif same old now; then swapped=$((swapped + 1))
  else failed "killed after step $step, the data is neither the old nor the new"; fi
  restore "$old"
  data now
  same old now || failed "after a kill at step $step, the same restore does not work"
  restore "$new"
done
[[ $stayed -eq 5 && $swapped -eq 2 ]] || failed "$stayed kills left the data as it was, and $swapped the restored data"
passed "killed after each of $((stayed + swapped)) steps: $stayed times the data stayed, $swapped times it was the restored data, and the next restore works"

# It calls the restore as the menu bar program does, in a process group of its own. KILL is for this caller, and TERM
# for that group.
cat >"$work/bin/caller" <<'SH'
#!/usr/bin/env bash
perl -e 'setpgrp; exec @ARGV' "$@" 2>"$STDERR" &
restore=$!
if [[ $SIGNAL == KILL ]]; then echo $$; else echo "-$restore"; fi >"$VICTIM"
wait $restore
echo $? >"$STDERR.code"
SH
chmod +x "$work/bin/caller"
signalled() { # <step> <KILL or TERM>
  : >"$STEPS"
  (
    STOP_AT=$1 SIGNAL=$2 STDERR="$work/stderr" PATH="$work/bin:$PATH" \
      "$work/bin/caller" "$backup_sh" restore "$old" "$work/bin/server"
    exit $?
  ) >/dev/null 2>&1 || true
  # A restore outlives its caller.
  for _ in $(seq 100); do
    pgrep -qf "backup.sh restore $old" || return 0
    sleep 0.1
  done
  failed "the restore does not end"
}
restore "$new"
signalled 4 KILL
data now
same new now || failed "a restore whose caller was killed changed the data"
grep -q "error: the program that asked for this restore is gone" "$work/stderr" || failed "it says: $(cat "$work/stderr")"
passed "a restore whose caller is gone leaves the data as it is"
signalled 4 TERM
data now
same new now && [[ $(cat "$work/stderr.code") -ne 0 ]] || failed "a restore that was asked to stop while it migrated did not"
for step in 5 6; do
  restore "$new"
  signalled $step TERM
  data now
  same old now && [[ $(cat "$work/stderr.code") -eq 0 ]] || failed "a restore that was asked to stop at step $step did not end the swap"
done
passed "asked to stop before the swap, it changes nothing, and in the swap, it ends it"

compose exec -T postgres psql -U lifeos -d lifeos -c "SELECT pg_sleep(600)" </dev/null >/dev/null 2>&1 &
other=$!
for _ in $(seq 50); do
  [[ $(sql postgres "SELECT count(*) FROM pg_stat_activity WHERE query LIKE 'SELECT pg_sleep%'") == 0 ]] || break
  sleep 0.1
done
kill -0 $other 2>/dev/null || failed "the other psql is not connected"
restore "$old"
data now
same old now || failed "with another psql connected, the data is not what was saved"
wait $other 2>/dev/null || true
passed "it works while another psql is connected"

undo_after_restore() { # <what> <what undo says> <lifeos arguments>...
  local what=$1 says=$2 file
  shift 2
  data old
  file=$(save manual)
  start_server
  lifeos "$@" >/dev/null
  data new
  ! same old new || failed "$what changed nothing"
  stop_server
  restore "$file"
  start_server
  lifeos undo >"$work/undo.txt" 2>&1 || true
  stop_server
  data now
  same old now || failed "$what, then a restore, then lifeos undo changed the data: $(cat "$work/undo.txt")"
  grep -qF "$says" "$work/undo.txt" || failed "$what, then a restore, then lifeos undo says: $(cat "$work/undo.txt")"
  passed "$what, then a restore, then lifeos undo leaves the restored data as it is"
}
undo_after_restore "a dropped Goal" "the Goal is not dropped any more" goal status "$goal" dropped
# lifeos says that it put the DuoCycle back. It was there already, and the server leaves it as it is.
undo_after_restore "a removed DuoCycle" "Took back \`lifeos duo-cycle remove\`" duo-cycle remove --on 2027-03-15
