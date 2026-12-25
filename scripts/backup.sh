#!/usr/bin/env bash
# Saves the database of one LifeOS to a file, and restores such a file.
#
# Usage: scripts/backup.sh save <folder> <reason>
#            Prints the path of the new backup. LifeOS can stay open.
#        scripts/backup.sh restore <file> <server binary>
#            Stop the server first. The server binary brings the backup up to its own version.
#
# LIFEOS_COMPOSE_PROJECT, LIFEOS_COMPOSE_FILE, and LIFEOS_DB_PORT say which LifeOS. None has a default.
#
# It exits with 0 when it is done, 1 when it failed, and 2 when it was called wrongly. A restore that
# fails has changed nothing. The last line of a failure starts with "error: " and says what to do.
set -euo pipefail

die() { echo "error: $1" >&2; exit "${2:-1}"; }
for setting in LIFEOS_COMPOSE_PROJECT LIFEOS_COMPOSE_FILE LIFEOS_DB_PORT; do
  [[ -n ${!setting:-} ]] || die "$setting is not set. It says which LifeOS to use" 2
done

alone=() # What starts docker, when a signal to this script's process group is not for docker
in_postgres() { ${alone[@]+"${alone[@]}"} docker compose -p "$LIFEOS_COMPOSE_PROJECT" -f "$LIFEOS_COMPOSE_FILE" exec -T "$@"; }
sql() { # <database> <statement>... Each statement is a transaction of its own.
  local database=$1 statement statements=()
  shift
  for statement in "$@"; do statements+=(-c "$statement"); done
  in_postgres -e PGOPTIONS="-c client_min_messages=warning" postgres \
    psql -qAt -v ON_ERROR_STOP=1 -U lifeos -d "$database" "${statements[@]}" </dev/null
}

save() { # <folder> <reason>
  local file
  umask 077
  mkdir -p "$1" || die "there is no folder $1, and it cannot be made. Check its path"
  file="$1/$(date +%Y%m%d-%H%M%S)-$2.dump"
  part="$file.part"
  # Two saves with one name in the same second: only one of them gets to write the .part file.
  (set -o noclobber && : >"$part") || die "cannot write a new file in $1. Check that you may write there, then try again"
  trap 'rm -f "$part"' EXIT
  [[ ! -e $file ]] || die "there is a backup $file already. Try again"

  in_postgres postgres pg_dump -Fc -U lifeos lifeos </dev/null >"$part" ||
    die "the data could not be copied. Check that Docker is running and the disk is not full, then try again"
  # Only reading all of it finds a file that was cut short. The list of its contents is at the start.
  in_postgres postgres pg_restore -f /dev/null <"$part" ||
    die "the new backup cannot be read, so it was not kept. Check that the disk is not full, then try again"
  mv "$part" "$file"
  echo "$file"
}

give_up() { # <what is wrong> <what to do>
  sql postgres "DROP DATABASE IF EXISTS lifeos_restored WITH (FORCE)" 2>/dev/null || true
  die "$1. Your data has not changed. $2"
}

# Loads the file beside the live database, and swaps the two only when the new one is ready to use.
restore() { # <file> <server binary>
  local said
  [[ -f $1 ]] || die "there is no backup $1. Choose another one"
  [[ -x $2 ]] || die "there is no server at $2. Install LifeOS again"

  # A run that was killed can have left either one, and a program in the container that still uses it.
  sql postgres "DROP DATABASE IF EXISTS lifeos_restored WITH (FORCE)" \
    "DROP DATABASE IF EXISTS lifeos_replaced WITH (FORCE)" \
    "CREATE DATABASE lifeos_restored" ||
    die "the database does not answer. Your data has not changed. Check that Docker is running, then try again"
  in_postgres postgres pg_restore --exit-on-error -U lifeos -d lifeos_restored <"$1" ||
    give_up "$1 is damaged, or it is not a backup" "Choose another one"
  # Migrating any other database works, and gives an empty LifeOS.
  [[ $(sql lifeos_restored "SELECT to_regclass('_sqlx_migrations') IS NOT NULL") == t ]] ||
    give_up "$1 is not a backup of LifeOS" "Choose another one"
  said=$(DATABASE_URL="postgres://lifeos:lifeos@127.0.0.1:$LIFEOS_DB_PORT/lifeos_restored" "$2" migrate 2>&1) || {
    echo "$said" >&2
    [[ $said != *"previously applied but is missing"* ]] ||
      give_up "this backup is from a newer LifeOS" "Update LifeOS first"
    give_up "this version of LifeOS cannot use $1" "Choose another one"
  }

  # When the menu bar program crashes, launchd starts it again, and that starts the server on the live data.
  kill -0 "$PPID" 2>/dev/null || give_up "the program that asked for this restore is gone" "Restore the backup again"
  # From here on, a request to stop waits. So the caller always learns whether the data was swapped.
  trap '' TERM
  alone=(perl -e 'setpgrp; exec @ARGV')
  # A database that someone is connected to cannot be renamed.
  sql postgres "SELECT pg_terminate_backend(pid, 5000) FROM pg_stat_activity
    WHERE datname IN ('lifeos', 'lifeos_restored')" >/dev/null &&
    sql postgres "BEGIN; ALTER DATABASE lifeos RENAME TO lifeos_replaced;
      ALTER DATABASE lifeos_restored RENAME TO lifeos; COMMIT" ||
    give_up "another program is using the data" "Stop the server and close database tools, then try again"
  sql postgres "DROP DATABASE lifeos_replaced WITH (FORCE)" ||
    echo "warning: the data from before is still in the database lifeos_replaced. The next restore removes it" >&2
}

if [[ $# -eq 3 && $1 == save && $3 =~ ^[a-z0-9][a-z0-9.-]*$ ]]; then save "$2" "$3"
elif [[ $# -eq 3 && $1 == restore ]]; then restore "$2" "$3"
else die "usage: backup.sh save <folder> <reason, such as daily> | backup.sh restore <file> <server binary>" 2
fi
