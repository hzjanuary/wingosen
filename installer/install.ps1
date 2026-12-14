# Exits 0 when installed, 3010 when installed but a sign-in is needed first,
# 2 when refused before anything changed, 1 when it failed (see common.ps1).
param([switch]$Quiet)
# 32-bit Windows has no ProgramFiles(x86), which common.ps1 builds paths
# from: refused before it is loaded, without changing anything.
if (-not [Environment]::Is64BitOperatingSystem) {
    Write-Host 'Nothing changed: this input method needs 64-bit Windows.' -ForegroundColor Red
    if (-not ($Quiet -or $env:NGOSEN_QUIET)) { Read-Host 'Press Enter to close' | Out-Null }
    exit 2
}
. (Join-Path $PSScriptRoot 'common.ps1')
$quiet = Test-Quiet $Quiet
$why = Get-UnsupportedReason -Install
if ($why) {
    Write-Host "Not installed: $why" -ForegroundColor Red
    Exit-Installer $ExitRefused $quiet
}
$code = $ExitFailed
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
    Remove-DataFile $ModeFile
    New-ShorthandFile
    Remove-LegacyLogs

    $hadVietnamese = @(Get-WinUserLanguageList | Where-Object { $_.LanguageTag -eq 'vi' }).Count -gt 0
    Add-TipToUser
    # Recorded at once: a later step that fails must not hide the sign-in.
    if (-not $hadVietnamese) { Set-SignInPending }
    # Last, so a failed install never leaves the toggle keys half changed.
    $hotkeys = Get-HotkeyValues
    try { Set-WindowsCtrlShift } catch { Set-HotkeyValues $hotkeys; throw }

    Remove-OldFiles
    [void](Remove-OldInstall)
    Start-Tray
    Write-Host "$AppName installed: $dll"
    if ($hadVietnamese -and -not (Test-SignInPending)) {
        Write-Host 'Ctrl+Shift (or Win+Space) switches between English and Vietnamese. Apps that were already open may need a restart.'
        $code = $ExitDone
    } else {
        # Windows keeps the keyboard layout it loaded when Vietnamese was added
        # until the next sign-in; until then the number row types Vietnamese letters.
        Write-Host 'Vietnamese was added to your languages. Restart Windows (or sign out and in) once,' -ForegroundColor Yellow
        Write-Host 'then Ctrl+Shift (or Win+Space) switches between English and Vietnamese.' -ForegroundColor Yellow
        $code = $ExitRestart
    }
} catch {
    Write-Host "Install failed: $_" -ForegroundColor Red
    # The tray program was stopped to replace it; the copy left in place
    # runs again rather than waiting for the next sign-in.
    if ((Test-Path (Join-Path $Dest $TrayExe)) -and -not (Get-Process ngosen-tray -ErrorAction SilentlyContinue)) {
        try { Start-Tray } catch { }
    }
}
Exit-Installer $code $quiet
