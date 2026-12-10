. (Join-Path $PSScriptRoot 'common.ps1')
try {
    $src = Get-ChildItem $PSScriptRoot -Filter 'ngosen-tsf-*.dll' | Select-Object -First 1
    if (-not $src) { throw 'ngosen-tsf-*.dll not found next to install.ps1' }
    $src32 = Get-ChildItem $PSScriptRoot -Filter 'ngosen-tsf32-*.dll' | Select-Object -First 1

    Test-SettingsWindowReady (Join-Path $PSScriptRoot 'settings')
    New-Item -ItemType Directory -Force $Dest | Out-Null
    Install-SettingsWindow (Join-Path $PSScriptRoot 'settings')
    Install-DiacriticsFiles $PSScriptRoot
    Unregister-All

    if ($src32 -and (Test-Path $Regsvr32x86)) {
        New-Item -ItemType Directory -Force $Dest32 | Out-Null
        $dll32 = Get-FreeDllPath $Dest32 $src32.Name
        Copy-Item $src32.FullName $dll32 -Force
        Invoke-Regsvr32 $dll32 -X86
    }
    # The 64-bit DLL registers last: the profile's icon then comes from it.
    New-Item -ItemType Directory -Force $Dest | Out-Null
    $dll = Get-FreeDllPath $Dest $src.Name
    Copy-Item $src.FullName $dll -Force
    Invoke-Regsvr32 $dll
    Move-OldSettings
    Move-OldData
    Set-TestSettings
    Grant-AppPackagesRead
    New-ModeFile
    New-ShorthandFile
    Remove-LegacyLogs

    $hadVietnamese = @(Get-WinUserLanguageList | Where-Object { $_.LanguageTag -eq 'vi' }).Count -gt 0
    Add-TipToUser
    # Last, so a failed install never leaves Windows without its Ctrl+Shift.
    $hotkeys = Get-HotkeyValues
    try { Disable-WindowsCtrlShift } catch { Set-HotkeyValues $hotkeys; throw }

    Remove-OldFiles
    Remove-OldInstall
    Write-Host "$AppName installed: $dll"
    if ($hadVietnamese) {
        Write-Host 'Switch to it with Win+Space. Apps that were already open may need a restart.'
    } else {
        # Windows keeps the keyboard layout it loaded when Vietnamese was added
        # until the next sign-in; until then the number row types Vietnamese letters.
        Write-Host 'Vietnamese was added to your languages. Restart Windows (or sign out and in) once,' -ForegroundColor Yellow
        Write-Host "then switch to $AppName with Win+Space." -ForegroundColor Yellow
    }
} catch {
    Write-Host "Install failed: $_" -ForegroundColor Red
}
if (-not $env:NGOSEN_QUIET) { Read-Host 'Press Enter to close' }
