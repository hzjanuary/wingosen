#!/usr/bin/env bash
# Builds NgoSen-Uninstall.exe into a package folder (tools/package.sh), then
# dist/NgoSen-Setup-<version>.exe from that folder.
# Usage: setup.sh <package folder> <version>
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
pkg=$(cd "$1" && pwd)
ver=$2
case "$pkg" in "$root"/dist/*) ;; *) echo "the package must be under dist/" >&2; exit 1 ;; esac
rel=${pkg#"$root"/}
image=wingosen-nsis:1
docker image inspect "$image" >/dev/null 2>&1 || docker build -t "$image" "$root/tools/build/nsis"
# The uninstaller from an earlier run must not end up inside itself or setup.exe twice.
rm -f "$pkg/NgoSen-Uninstall.exe"
nsis() {
  docker run --rm --user "$(id -u):$(id -g)" -v "$root:/src" -w /src/installer "$image" \
    makensis -V2 -WX -DVERSION="$ver" -DICON=/src/settings/ngosen.ico "$@"
}
nsis -DPACKAGE="/src/$rel" -DOUTFILE="/src/$rel/NgoSen-Uninstall.exe" uninstaller.nsi
nsis -DPACKAGE="/src/$rel" -DOUTFILE="/src/dist/NgoSen-Setup-$ver.exe" setup.nsi
echo "$root/dist/NgoSen-Setup-$ver.exe"
