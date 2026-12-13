# Exits 0 when removed, 3010 when removed but files go at the next restart,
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
$why = Get-UnsupportedReason
if ($why) {
    Write-Host "Not removed: $why" -ForegroundColor Red
    Exit-Installer $ExitRefused $quiet
}
try {
    Stop-SettingsWindow
    # Settings saved by a build from before the rename hold its saved hotkeys.
    Move-OldSettings
    # Before the mode file below is removed.
    Move-OldData
    Remove-LegacyLogs
    Remove-TipFromUser
    Remove-TestSettings
    Revoke-AppPackagesRead
    $settingsLeft = Remove-SettingsWindow
    $settingsLeft += Remove-DiacriticsFiles
    Restore-WindowsCtrlShift
    Remove-DataFile $ModeFile
    # What was learned is removed after this, as the user: forget-learned.ps1.
    Unregister-All
    $later = 0
    foreach ($dir in $Dest, $Dest32) {
        if (-not (Test-Path $dir)) { continue }
        $left = if ($dir -eq $Dest) { $settingsLeft } else { 0 }
        Get-ChildItem $dir -Filter 'ngosen-tsf*.dll' -ErrorAction SilentlyContinue |
            ForEach-Object { if (-not (Remove-FileOrLater $_.FullName)) { $left++ } }
        if ($left -eq 0) { Remove-Item $dir -Force -ErrorAction SilentlyContinue }
        else { [void][NgoSen.Native]::MoveFileEx($dir, [NullString]::Value, 4) }
        $later += $left
    }
    $later += Remove-OldInstall
    if ($later -gt 0) {
        Write-Host "$later file(s) are still loaded by running apps; Windows deletes them at the next restart."
    }
    Write-Host "$AppName removed."
    $code = if ($later -gt 0) { $ExitRestart } else { $ExitDone }
} catch {
    Write-Host "Uninstall failed: $_" -ForegroundColor Red
    $code = $ExitFailed
}
# uninstall.cmd forgets what was learned only after a removal that worked.
Exit-Installer $code $quiet
