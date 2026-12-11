. (Join-Path $PSScriptRoot 'common.ps1')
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
    Remove-OldInstall
    if ($later -gt 0) {
        Write-Host "$later file(s) are still loaded by running apps; Windows deletes them at the next restart."
    }
    Write-Host "$AppName removed."
    $failed = $false
} catch {
    Write-Host "Uninstall failed: $_" -ForegroundColor Red
    $failed = $true
}
if (-not $env:NGOSEN_QUIET) { Read-Host 'Press Enter to close' }
# uninstall.cmd forgets what was learned only after a removal that worked.
if ($failed) { exit 1 }
