#!/bin/sh
# AppStream metadata for the AppImage, made from the Flatpak's metainfo so the description,
# screenshots and links live in one file. The AppImage catalog (appimage.github.io) reads it
# from usr/share/metainfo/<desktop file name>.appdata.xml; without it the catalog shows only the
# desktop entry. Tauri runs this as beforeBundleCommand (from the repository root).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 -E '^version *= *"' "$root/src-tauri/Cargo.toml" | cut -d'"' -f2)
date=$(date -u -d "@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%F)
out="$root/src-tauri/target/appimage/laufzeit.appdata.xml"
mkdir -p "$(dirname "$out")"
# Tauri names the AppImage's desktop entry after productName, not after the Flatpak id.
sed -E \
  -e 's|<launchable type="desktop-id">[^<]*</launchable>|<launchable type="desktop-id">laufzeit.desktop</launchable>|' \
  -e "s|<release version=\"[^\"]*\" date=\"[^\"]*\"/>|<release version=\"$version\" date=\"$date\"/>|" \
  "$root/flatpak/io.github.firsttris.Laufzeit.metainfo.xml" > "$out"
grep -q '<launchable type="desktop-id">laufzeit.desktop</launchable>' "$out"
grep -q "<release version=\"$version\"" "$out"
