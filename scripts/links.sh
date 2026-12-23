#!/usr/bin/env bash
# Links the lifeos command and the skill of the installed app into the folders where shells and
# AI agents look for them. Only prod has links, so a rehearsal changes nothing.
# A link into the app is ours, also when it leads nowhere. Anything else in its place stays.
#
# Usage: scripts/links.sh make      link what the installed app has, and unlink what it lacks
#        scripts/links.sh remove
set -euo pipefail

source "$(dirname "$0")/instance.sh"
[[ $# -eq 1 && ($1 == make || $1 == remove) ]] || die "usage: scripts/links.sh make | remove"
command=$1
[[ $instance == prod ]] || exit 0

leave() { echo "warning: left $1 as it is. It is $2, not a link into $name" >&2; }

update() { # <link> <path in the app>
  local link=$1 target="$installed/$2" current=
  if [[ -L $link ]]; then
    current=$(readlink "$link")
    [[ $current == "$installed/"* ]] || { leave "$link" "a link to $current"; return 0; }
  elif [[ -d $link ]]; then leave "$link" "a folder"; return 0
  elif [[ -e $link ]]; then leave "$link" "a file"; return 0
  fi

  if [[ $command == make && -e $target ]]; then
    [[ $current != "$target" ]] || return 0
    mkdir -p "$(dirname "$link")" && ln -sfn "$target" "$link" && echo "linked $link"
  elif [[ -n $current ]]; then
    rm "$link" && echo "removed the link $link"
  fi
}

failed=0
update "$HOME/.local/bin/lifeos" Contents/Helpers/lifeos || failed=1
update "$HOME/.agents/skills/lifeos" Contents/Resources/skills/lifeos || failed=1
update "$HOME/.claude/skills/lifeos" Contents/Resources/skills/lifeos || failed=1
exit $failed
