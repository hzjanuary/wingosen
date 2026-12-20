#!/usr/bin/env bash
# Copies the word lists the typing core takes as text (English words, words kept on Space)
# the chat abbreviations the settings window lists, and the spelling dictionary it takes out of
# backup files of the Linux editions
# from ngosen/ngosen at the commit wingosen-typing pins. Run after bumping that pin.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
rev=$(sed -n 's/^ngosen-bamboo = .*rev = "\([0-9a-f]*\)".*/\1/p' "$root/crates/wingosen-typing/Cargo.toml")
dir="$root/crates/wingosen-typing/data"
files="english-common.txt english-common.txt.license keep-words.txt keep-words.txt.license chat-shorthand.tsv chat-shorthand.tsv.license dictionaries/vietnamese.cm.dict dictionaries/LICENSE.vietnamese.cm.dict"
# Fetch all of them first: a failed download must not leave an empty or mixed set,
# which include_str! would build in without complaint.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for f in $files; do
  gh api "repos/ngosen/ngosen/contents/data/$f?ref=$rev" -H "Accept: application/vnd.github.raw" > "$tmp/${f##*/}"
  [ -s "$tmp/${f##*/}" ] || { echo "empty download: $f" >&2; exit 1; }
done
mkdir -p "$dir"
for f in $files; do mv "$tmp/${f##*/}" "$dir/${f##*/}"; done
# tools/package.sh ships the notices by this ending.
mv "$dir/LICENSE.vietnamese.cm.dict" "$dir/vietnamese.cm.dict.license"
echo "word lists from ngosen/ngosen $rev"
