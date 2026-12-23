#!/usr/bin/env bash
# Installs a release that scripts/release.sh built, and starts its server now and at every login.
# It backs up the database first. If the new server is not healthy, the old app and data come back.
#
# Usage: scripts/deploy.sh <version> [backup.dump]
# With a backup, the database becomes that backup. Use it to go back over a migration.
set -euo pipefail

source "$(dirname "$0")/instance.sh"
[[ $# -eq 1 || $# -eq 2 ]] || die "usage: scripts/deploy.sh <version> [backup.dump]"
version=$1 restore_from=${2:-}
valid_version "$version"
release="$support/releases/$version/$name.app"
previous="$support/previous.app"
[[ -d $release ]] || die "there is no release $version in $support/releases"
[[ -z $restore_from || -f $restore_from ]] || die "there is no backup $restore_from"
docker version >/dev/null 2>&1 || die "Docker is not running. Start Docker Desktop, then run this again"

compose() { LIFEOS_DB_PORT=$db_port docker compose -p "$project" -f "$release/$helper/Contents/Resources/compose.yaml" "$@"; }
sql() { compose exec -T postgres psql -q -v ON_ERROR_STOP=1 -U lifeos -d postgres -c "$1"; }

stop_server() {
  launchctl bootout "gui/$UID/$label" 2>/dev/null || true
  for _ in {1..100}; do
    launchctl print "gui/$UID/$label" >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  die "the server of $name does not stop"
}

start_server() {
  mkdir -p "$(dirname "$agent")" "$logs"
  cat >"$agent.new" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>$label</string>
<key>ProgramArguments</key><array><string>$installed/$helper/Contents/MacOS/ServerMenu</string></array>
<key>EnvironmentVariables</key><dict>
<key>PATH</key><string>/usr/local/bin:/opt/homebrew/bin:$HOME/.docker/bin:/usr/bin:/bin:/usr/sbin:/sbin</string>
</dict>
<key>RunAtLoad</key><true/>
<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
<key>LimitLoadToSessionType</key><string>Aqua</string>
<key>ProcessType</key><string>Interactive</string>
<key>StandardErrorPath</key><string>$logs/menu.log</string>
</dict></plist>
XML
  plutil -lint -s "$agent.new"
  mv "$agent.new" "$agent"
  launchctl enable "gui/$UID/$label"
  launchctl bootstrap "gui/$UID" "$agent"
}

# Until the server of the installed app answers as version $1.
healthy() {
  for _ in {1..60}; do
    [[ $("$installed/$helper/Contents/MacOS/ServerMenu" --version-running 2>/dev/null) != "$1" ]] || return 0
    sleep 1
  done
  return 1
}

# Loads a dump beside the live database, then swaps the two, so a bad dump changes nothing.
restore() {
  sql "DROP DATABASE IF EXISTS lifeos_restored WITH (FORCE)" &&
    sql "CREATE DATABASE lifeos_restored" &&
    compose exec -T postgres pg_restore --exit-on-error -U lifeos -d lifeos_restored <"$1" &&
    sql "DROP DATABASE IF EXISTS lifeos WITH (FORCE)" &&
    sql "ALTER DATABASE lifeos_restored RENAME TO lifeos"
}

while pgrep -qf "^$installed/Contents/MacOS/LifeOS"; do
  echo "quit $name to continue"
  sleep 2
done

had_data=$(docker volume ls -q --filter "name=^${project}_pgdata$")
stop_server
backup=
undo() {
  trap - EXIT
  set +e
  echo "error: $version did not start. See $logs" >&2
  stop_server
  if [[ ! -d $previous ]]; then
    rm -f "$agent"
    echo "nothing was installed before, so $name is stopped" >&2
    exit 1
  fi
  [[ -z $backup ]] || restore "$backup" || echo "error: the data was not restored. It is in $backup" >&2
  [[ ! -d $installed ]] || rm -r "$installed"
  mv "$previous" "$installed"
  old=$(plutil -extract CFBundleShortVersionString raw "$installed/Contents/Info.plist")
  start_server
  healthy "$old" && echo "$old is running again, with its data" >&2 || echo "error: $old does not start either" >&2
  exit 1
}
# A run that stopped halfway left the old app here.
if [[ -d $previous && ! -d $installed ]]; then mv "$previous" "$installed"; fi
[[ ! -d $previous ]] || rm -r "$previous"
[[ ! -d $installed ]] || cp -Rc "$installed" "$previous"
trap undo EXIT

compose up -d --wait
if [[ -n $had_data ]]; then
  mkdir -p "$support/backups"
  file="$support/backups/$(date +%Y%m%d-%H%M%S)-before-$version.dump"
  compose exec -T postgres pg_dump -Fc -U lifeos lifeos >"$file.part"
  mv "$file.part" "$file"
  backup=$file
  echo "backed up to $backup"
fi
[[ -z $restore_from ]] || restore "$restore_from"

mkdir -p "$(dirname "$installed")"
rm -rf "$installed.new"
cp -Rc "$release" "$installed.new"
[[ ! -d $installed ]] || rm -r "$installed"
mv "$installed.new" "$installed"
start_server
healthy "$version"
trap - EXIT
[[ ! -d $previous ]] || rm -r "$previous"
"$(dirname "$0")/links.sh" make || echo "warning: some links are missing. $name itself is installed" >&2
echo "$name $version is running. Open it from $installed"
