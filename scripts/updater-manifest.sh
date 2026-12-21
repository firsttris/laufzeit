#!/bin/sh
# latest.json for Laufzeit's updater (src-tauri/src/commands/app_update.rs): the version and, per
# package, the release file to download and its signature (the .sig Tauri writes next to each
# bundle when TAURI_SIGNING_PRIVATE_KEY is set). Every app looks for it at
# releases/latest/download/latest.json, so the newest release always answers. Run by release.yml
# after `tauri build`: scripts/updater-manifest.sh <bundle dir> <output file>.
set -eu
bundle=$1
out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(jq -r .version "$root/package.json")
base="https://github.com/firsttris/laufzeit/releases/download/v$version"

# The one file of a kind, with its signature; anything else is a broken build.
entry() {
  key=$1
  pattern=$2
  files=$(find "$bundle" -type f -name "$pattern")
  count=$(printf '%s\n' "$files" | grep -c . || true)
  if [ "$count" -ne 1 ]; then
    echo "Expected one $pattern in $bundle, found $count" >&2
    exit 1
  fi
  if [ ! -s "$files.sig" ]; then
    echo "No signature for $files: is TAURI_SIGNING_PRIVATE_KEY set?" >&2
    exit 1
  fi
  jq -n --arg key "$key" --arg url "$base/$(basename "$files")" --rawfile sig "$files.sig" \
    '{($key): {url: $url, signature: ($sig | rtrimstr("\n"))}}'
}

# Collected first: an `exit` in `entry` ends only the subshell, which `set -e` then stops on.
entries=$(
  entry linux-x86_64-appimage '*.AppImage'
  entry linux-x86_64-deb '*.deb'
  entry linux-x86_64-rpm '*.rpm'
)
printf '%s\n' "$entries" | jq -s --arg version "$version" --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg notes "https://github.com/firsttris/laufzeit/releases/tag/v$version" \
  '{version: $version, notes: $notes, pub_date: $date, platforms: add}' > "$out"
echo "Wrote $out for $version"
