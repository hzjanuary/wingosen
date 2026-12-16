#!/usr/bin/env bash
# Prints the version of Ngó Sen for Windows, kept in the workspace Cargo.toml.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
ver=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")
[[ $ver =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "no x.y.z version in Cargo.toml: '$ver'" >&2; exit 1; }
echo "$ver"
