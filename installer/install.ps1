. (Join-Path $PSScriptRoot 'common.ps1')
try {
    $src = Get-ChildItem $PSScriptRoot -Filter 'wingosen-tsf-*.dll' | Select-Object -First 1
    if (-not $src) { throw 'wingosen-tsf-*.dll not found next to install.ps1' }

    $old = Get-RegisteredDll
    if ($old -and (Test-Path $old)) { Invoke-Regsvr32 $old -Unregister }

    New-Item -ItemType Directory -Force $Dest | Out-Null
    $dll = Join-Path $Dest $src.Name
    Copy-Item $src.FullName $dll -Force
    Invoke-Regsvr32 $dll

    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi) {
        $list.Add('vi')
        $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
        # A new language comes with the Windows Vietnamese keyboard; keep only wingosen.
        $vi.InputMethodTips.Clear()
    }
    if (-not ($vi.InputMethodTips | Where-Object { $_ -ieq $Tip })) { $vi.InputMethodTips.Add($Tip) }
    Set-WinUserLanguageList $list -Force

    Remove-OldFiles
    Write-Host "wingosen installed: $dll"
    Write-Host 'Switch to it with Win+Space. Apps that were already open may need a restart.'
} catch {
    Write-Host "Install failed: $_" -ForegroundColor Red
}
if (-not $env:WINGOSEN_QUIET) { Read-Host 'Press Enter to close' }
