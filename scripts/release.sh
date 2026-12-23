#!/usr/bin/env bash
# Releases what is on GitHub's main: tests it, builds it, tags it, and installs it as prod.
# It works in a checkout of its own, so it does not touch what you are in the middle of.
#
# Usage: scripts/release.sh <version>      for example 1.2.0
#        scripts/release.sh --rehearse     the current commit, as the separate app "LifeOS Rehearsal"
set -euo pipefail

cd "$(dirname "$0")/.."
[[ ${1:-} != --rehearse ]] || export LIFEOS_INSTANCE=rehearsal
source scripts/instance.sh
[[ $# -eq 1 ]] || die "usage: scripts/release.sh <version> | --rehearse"
export PATH="$HOME/.cargo/bin:$PATH"

if [[ $instance == rehearsal ]]; then
  commit=$(git rev-parse HEAD) version="0.0.0-$(date +%Y%m%d.%H%M%S)"
else
  version=$1
  valid_version "$version"
  git fetch -q --tags origin main
  commit=$(git rev-parse origin/main)
  if tagged=$(git rev-parse -q --verify "v$version^{commit}"); then
    [[ $tagged == "$commit" ]] || die "v$version is already released. Pick the next version"
  fi
fi
echo "releasing $(git log -1 --format='%h %s' "$commit") as $version"

checkout="$HOME/Library/Caches/LifeOS/release"
git worktree prune
if [[ -d $checkout ]]; then git -C "$checkout" checkout -q --detach "$commit"
else git worktree add -q --detach "$checkout" "$commit"; fi
[[ -z $(git -C "$checkout" status --porcelain) ]] || die "$checkout has changes. It is only for releases"

cd "$checkout"
docker compose up -d --wait
swift test --package-path mac &
swift_tests=$!
# The tests of cli run the built server.
cargo build -p server
cargo test -p domain -p server -p cli
wait $swift_tests

scripts/bundle.sh "$version" "$support/releases/$version/$name.app"
if [[ $instance == prod ]]; then
  git rev-parse -q --verify "v$version" >/dev/null || git tag -a "v$version" -m "LifeOS $version" "$commit"
  git push -q origin "v$version"
fi
scripts/deploy.sh "$version"
