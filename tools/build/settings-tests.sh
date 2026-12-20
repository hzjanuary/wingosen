#!/usr/bin/env bash
# Run the settings window's logic tests (tools/settings-tests) in the .NET SDK
# container, building on a tmpfs.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$HOME/.cache/wingosen-nuget"
# BACKUP_SAMPLE=<file>: also write the backup file the tests restore.
sample=()
if [ -n "${BACKUP_SAMPLE:-}" ]; then
  sample=(-e "BACKUP_SAMPLE=/out/$(basename "$BACKUP_SAMPLE")" -v "$(dirname "$BACKUP_SAMPLE"):/out")
fi
docker run --rm --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e DOTNET_CLI_HOME=/tmp -e DOTNET_CLI_TELEMETRY_OPTOUT=1 -e DOTNET_NOLOGO=1 \
  -e NUGET_PACKAGES=/nuget -v "$HOME/.cache/wingosen-nuget:/nuget" \
  "${sample[@]}" \
  -v "$root:/src:ro" --tmpfs /build:rw,exec,size=1g \
  mcr.microsoft.com/dotnet/sdk:10.0 sh -c 'mkdir -p /build/tools /build/settings /build/crates/wingosen-typing/data &&
    cp /src/crates/wingosen-typing/data/vietnamese.cm.dict /build/crates/wingosen-typing/data/ &&
    cp -r /src/tools/settings-tests /build/tools/ && cp /src/settings/*.cs /src/settings/keys.tsv /build/settings/ &&
    cd /build/tools/settings-tests && dotnet run -c Release'
