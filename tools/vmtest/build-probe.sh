#!/usr/bin/env bash
# Builds the in-VM measurement helper (probe.exe) in the same pinned container as the DLL.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
image=wingosen-build:1
t=x86_64-pc-windows-gnullvm
docker image inspect "$image" >/dev/null 2>&1 || docker build -t "$image" "$root/tools/build"
mkdir -p "$root/dist" "$HOME/.cache/wingosen-cargo"
docker run --rm --user "$(id -u):$(id -g)" \
  -v "$root:/src" -w /src \
  -v "$HOME/.cache/wingosen-cargo:/cargo-home" -e CARGO_HOME=/cargo-home \
  --tmpfs /build:rw,exec,size=8g -e CARGO_TARGET_DIR=/build \
  -e RUSTFLAGS="-C target-feature=+crt-static" \
  "$image" bash -c "cargo build --release -p vmtest-probe --target $t && cp /build/$t/release/probe.exe /src/dist/probe.exe"
echo "$root/dist/probe.exe"
