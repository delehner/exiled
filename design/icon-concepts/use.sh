#!/usr/bin/env bash
# Makes one concept the app icon: regenerates src-tauri/icons/* (window, tray, installer).
# Usage: design/icon-concepts/use.sh <severed-ring|ember-eye|cast-out-shield>
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
svg="$root/design/icon-concepts/${1:?concept name}.svg"
[[ -f "$svg" ]] || { echo "no such concept: $svg" >&2; exit 1; }
cd "$root"
npx tauri icon "$svg"
# Desktop only: drop what the CLI also makes for mobile.
rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/64x64.png
