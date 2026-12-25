#!/usr/bin/env bash
# Builds this checkout as one app: the client, the server, the menu bar program that runs it,
# the lifeos command, and its skill.
# Usage: scripts/bundle.sh <version> <out.app>
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
source scripts/instance.sh
[[ $# -eq 2 ]] || die "usage: scripts/bundle.sh <version> <out.app>"
version=$1 out=$2
valid_version "$version"
export PATH="$HOME/.cargo/bin:$PATH"

LIFEOS_VERSION=$version cargo build --release -p server -p cli &
rust=$!
swift build -c release --package-path mac --product LifeOS
swift build -c release --package-path mac --product ServerMenu
wait $rust
bin=$(swift build -c release --package-path mac --show-bin-path)

# Info.plist for one of the two apps: <file> <name> <executable> <id> [extra keys]
info() {
  cat >"$1" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$2</string>
<key>CFBundleDisplayName</key><string>$2</string>
<key>CFBundleExecutable</key><string>$3</string>
<key>CFBundleIdentifier</key><string>$4</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LifeOSName</key><string>$name</string>
<key>LifeOSServerPort</key><integer>$server_port</integer>
<key>LifeOSDatabasePort</key><integer>$db_port</integer>
<key>LifeOSComposeProject</key><string>$project</string>
${5:-}
</dict></plist>
XML
  plutil -lint -s "$1"
}

stage=$(mktemp -d)
trap 'rm -r "$stage"' EXIT
app="$stage/app.app" menu="$stage/app.app/$helper"
mkdir -p "$app/Contents/"{MacOS,Helpers,Resources/skills} "$menu/Contents/"{MacOS,Resources}
cp "$bin/LifeOS" "$app/Contents/MacOS/"
cp -R "$bin/LifeOSMac_LifeOSUI.bundle" "$app/Contents/Resources/"
info "$app/Contents/Info.plist" "$name" LifeOS "$bundle_id" "<key>LifeOSReminds</key><$reminds/>"
# Not in MacOS: where file names ignore case, lifeos would overwrite LifeOS.
cp "${CARGO_TARGET_DIR:-target}/release/lifeos" "$app/Contents/Helpers/"
cp -R skills/lifeos "$app/Contents/Resources/skills/"
cp "$bin/ServerMenu" "$menu/Contents/MacOS/"
cp "${CARGO_TARGET_DIR:-target}/release/server" "$menu/Contents/MacOS/lifeos-server"
cp compose.yaml scripts/backup.sh "$menu/Contents/Resources/"
info "$menu/Contents/Info.plist" "$name Server" ServerMenu "$label" "<key>LSUIElement</key><true/>"

# Signed for this Mac only. Another Mac would need a Developer ID.
codesign --force --sign - "$menu/Contents/MacOS/lifeos-server"
codesign --force --sign - "$menu"
codesign --force --sign - "$app/Contents/Helpers/lifeos"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

mkdir -p "$(dirname "$out")"
[[ ! -e $out ]] || rm -r "$out"
mv "$app" "$out"
echo "built $out"
