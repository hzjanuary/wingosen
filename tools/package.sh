#!/usr/bin/env bash
# Builds the x64 DLL and puts it with the install scripts into dist/wingosen-<stamp>/.
# The DLL name carries the stamp: a DLL loaded in a running app cannot be overwritten.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
"$root/tools/build/build.sh" x64 >/dev/null
stamp=$(date -u +%Y%m%d%H%M)
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/crates/wingosen-tsf/Cargo.toml" | head -1)
out="$root/dist/wingosen-$ver-$stamp"
mkdir -p "$out"
cp "$root/dist/wingosen-x86_64-pc-windows-gnullvm.dll" "$out/wingosen-tsf-$ver-$stamp.dll"
cp "$root"/installer/*.cmd "$root"/installer/*.ps1 "$out/"
# PowerShell 5 reads BOM-less scripts as ANSI; keep them ASCII.
if grep -lP '[^\x00-\x7F]' "$out"/*.ps1; then echo "non-ASCII in installer scripts" >&2; exit 1; fi
# Windows wants CRLF in .cmd files.
sed -i 's/\r\?$/\r/' "$out"/*.cmd
echo "$out"
