#!/usr/bin/env bash
# Renders the V/E mode icons the DLL embeds, one PNG per taskbar size.
# The SVGs are Ngo Sen's plain V / E tray icons (ngosen/ngosen data/icons).
set -euo pipefail
dir=$(cd "$(dirname "$0")/.." && pwd)/crates/wingosen-tsf/icons
for svg in "$dir"/*.svg; do
  name=$(basename "$svg" .svg)
  for size in 16 20 24 32 40 48; do
    rsvg-convert -w "$size" -h "$size" "$svg" -o "$dir/$name-$size.png"
  done
done
