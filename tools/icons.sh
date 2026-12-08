#!/usr/bin/env bash
# Renders the mode icons the DLL embeds, one PNG per taskbar size.
# v.svg and e.svg are Ngo Sen's colour tray icons (ngosen/ngosen data/icons) without
# the tray margin; v-/e-white and -black are thin V / E letters for the TrayIcon=letters
# setting, drawn to match the Windows taskbar.
set -euo pipefail
dir=$(cd "$(dirname "$0")/.." && pwd)/crates/wingosen-tsf/icons
for svg in "$dir"/*.svg; do
  name=$(basename "$svg" .svg)
  for size in 16 20 24 32 40 48; do
    rsvg-convert -w "$size" -h "$size" "$svg" -o "$dir/$name-$size.png"
  done
done
