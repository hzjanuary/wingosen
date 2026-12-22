#!/bin/bash
cd "$(dirname "$0")"
docker run --rm -v "$PWD":/src -w /src -v /dev/shm/win32-spike:/w -e CARGO_TARGET_DIR=/w/t -v wingosen-cargo:/usr/local/cargo/registry wingosen-build:1 bash -c "cargo build --release --target x86_64-pc-windows-gnullvm 2>&1 | grep -E '^(error|warning)' -A9 | head -${1:-200}; chown 1000:1000 Cargo.lock; chown -R 1000:1000 /w"
cp /dev/shm/win32-spike/t/x86_64-pc-windows-gnullvm/release/{win32-spike,dump}.exe . && ls -l *.exe
