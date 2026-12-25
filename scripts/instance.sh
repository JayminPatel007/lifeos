# Sourced by the release scripts. Everything that tells one installed LifeOS
# from another is here. Development is not installed: see scripts/dev.sh.
#
#              server  Postgres  compose project
# development  50051   55432     lifeos-ppv
# prod         50151   55433     lifeos-prod
# rehearsal    50152   55434     lifeos-rehearsal
#
# Only prod gives reminders, so that one Mac never gives the same one twice.
instance=${LIFEOS_INSTANCE:-prod}
case $instance in
prod) name="LifeOS" server_port=50151 db_port=55433 reminds=true ;;
rehearsal) name="LifeOS Rehearsal" server_port=50152 db_port=55434 reminds=false ;;
*) echo "error: LIFEOS_INSTANCE is prod or rehearsal, not $instance" >&2; exit 2 ;;
esac
project="lifeos-$instance"
bundle_id="io.github.jayminpatel007.lifeos.$instance"
label="$bundle_id.server"
installed="$HOME/Applications/$name.app"
support="$HOME/Library/Application Support/$name"
logs="$HOME/Library/Logs/$name"
agent="$HOME/Library/LaunchAgents/$label.plist"
helper="Contents/Helpers/LifeOS Server.app"

die() { echo "error: $*" >&2; exit 1; }
valid_version() { [[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-z0-9.]+)?$ ]] || die "$1 is not a version such as 1.2.0"; }
