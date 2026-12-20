#!/usr/bin/env bash
# Build the settings window (WPF on .NET Framework 4.8) on Linux, in the .NET
# SDK container, into dist/settings/. EnableWindowsTargeting and the
# Microsoft.NETFramework.ReferenceAssemblies package make this possible
# without Windows.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
ver=$("$root/tools/version.sh")
image=mcr.microsoft.com/dotnet/sdk:10.0
mkdir -p "$root/dist" "$HOME/.cache/wingosen-nuget"
rm -rf "$root/dist/settings"
# The sources are copied to a tmpfs: obj/ and bin/ never land on disk.
docker run --rm --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e DOTNET_CLI_HOME=/tmp -e DOTNET_CLI_TELEMETRY_OPTOUT=1 -e DOTNET_NOLOGO=1 \
  -e NUGET_PACKAGES=/nuget -v "$HOME/.cache/wingosen-nuget:/nuget" \
  -v "$root:/src" --tmpfs /build:rw,exec,size=2g \
  -e VER="$ver" "$image" sh -c 'cp -r /src/settings /build/ &&
    sed -i "s/version=\"0.0.0.0\"/version=\"$VER.0\"/" /build/settings/app.manifest &&
    grep -q "version=\"$VER.0\"" /build/settings/app.manifest &&
    mkdir -p /build/crates/wingosen-tsf && cp -r /src/crates/wingosen-tsf/icons /build/crates/wingosen-tsf/ &&
    mkdir -p /build/crates/wingosen-typing/data && cp /src/crates/wingosen-typing/data/chat-shorthand.tsv /src/crates/wingosen-typing/data/vietnamese.cm.dict /build/crates/wingosen-typing/data/ &&
    cd /build/settings &&
    dotnet build -c Release -nologo -v:q -p:Version="$VER" -o /build/out && mkdir -p /src/dist/settings &&
    cp /build/out/*.exe /build/out/*.exe.config /build/out/*.dll /src/dist/settings/ &&
    cp /nuget/wpf-ui/4.3.0/LICENSE.md /src/dist/settings/WPF-UI-LICENSE.md &&
    cp /nuget/wpf-ui/4.3.0/ThirdPartyNotices.txt /src/dist/settings/WPF-UI-ThirdPartyNotices.txt &&
    cp /src/settings/NET-PACKAGES-LICENSE.txt /src/dist/settings/'
ls -l "$root/dist/settings"
