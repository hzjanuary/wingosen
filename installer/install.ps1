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
    Set-TestSettings

    $hadVietnamese = @(Get-WinUserLanguageList | Where-Object { $_.LanguageTag -eq 'vi' }).Count -gt 0
    Add-TipToUser

    Remove-OldFiles
    Write-Host "wingosen installed: $dll"
    if ($hadVietnamese) {
        Write-Host 'Switch to it with Win+Space. Apps that were already open may need a restart.'
    } else {
        # Windows keeps the keyboard layout it loaded when Vietnamese was added
        # until the next sign-in; until then the number row types Vietnamese letters.
        Write-Host 'Vietnamese was added to your languages. Restart Windows (or sign out and in) once,' -ForegroundColor Yellow
        Write-Host 'then switch to wingosen with Win+Space.' -ForegroundColor Yellow
    }
} catch {
    Write-Host "Install failed: $_" -ForegroundColor Red
}
if (-not $env:WINGOSEN_QUIET) { Read-Host 'Press Enter to close' }
