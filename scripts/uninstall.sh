#!/usr/bin/env bash
# Removes an installed LifeOS, its login item, and the links into it. Its database, backups, and releases stay.
# Usage: LIFEOS_INSTANCE=rehearsal scripts/uninstall.sh
set -euo pipefail

source "$(dirname "$0")/instance.sh"
launchctl bootout "gui/$UID/$label" 2>/dev/null || true
rm -f "$agent" "$HOME/Library/Application Support/LifeOS/sockets/127.0.0.1-$server_port.sock"
[[ ! -d $installed ]] || rm -r "$installed"
"$(dirname "$0")/links.sh" remove || echo "warning: some links into $name are still there" >&2
docker compose -p "$project" down
echo "removed $name. Its data is in the Docker volume ${project}_pgdata, its backups in $support"
