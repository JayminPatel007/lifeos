#!/usr/bin/env bash
# Removes an installed LifeOS and its login item. Its database, backups, and releases stay.
# Usage: LIFEOS_INSTANCE=rehearsal scripts/uninstall.sh
set -euo pipefail

source "$(dirname "$0")/instance.sh"
launchctl bootout "gui/$UID/$label" 2>/dev/null || true
rm -f "$agent"
[[ ! -d $installed ]] || rm -r "$installed"
docker compose -p "$project" down
echo "removed $name. Its data is in the Docker volume ${project}_pgdata, its backups in $support"
