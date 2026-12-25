#!/usr/bin/env bash
# Saves the database of one LifeOS to a file, and restores such a file.
#
# Usage: scripts/backup.sh save <folder> <reason>    prints the path of the new backup
#        scripts/backup.sh restore <file>
#
# LIFEOS_COMPOSE_PROJECT, LIFEOS_COMPOSE_FILE, and LIFEOS_DB_PORT say which LifeOS.
set -euo pipefail

compose() { docker compose -p "$LIFEOS_COMPOSE_PROJECT" -f "$LIFEOS_COMPOSE_FILE" "$@"; }
sql() { compose exec -T postgres psql -q -v ON_ERROR_STOP=1 -U lifeos -d postgres -c "$1"; }

save() { # <folder> <reason>
  local file
  mkdir -p "$1"
  file="$1/$(date +%Y%m%d-%H%M%S)-$2.dump"
  compose exec -T postgres pg_dump -Fc -U lifeos lifeos >"$file.part"
  mv "$file.part" "$file"
  echo "$file"
}

# Loads a dump beside the live database, then swaps the two, so a bad dump changes nothing.
restore() { # <file>
  sql "DROP DATABASE IF EXISTS lifeos_restored WITH (FORCE)"
  sql "CREATE DATABASE lifeos_restored"
  compose exec -T postgres pg_restore --exit-on-error -U lifeos -d lifeos_restored <"$1"
  sql "DROP DATABASE IF EXISTS lifeos WITH (FORCE)"
  sql "ALTER DATABASE lifeos_restored RENAME TO lifeos"
}

case "${1:-} $#" in
"save 3") save "$2" "$3" ;;
"restore 2") restore "$2" ;;
*) echo "error: usage: scripts/backup.sh save <folder> <reason> | restore <file>" >&2; exit 2 ;;
esac
