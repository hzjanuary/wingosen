. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Stop-SettingsWindow
    Remove-TipFromUser
    Remove-TestSettings
    Revoke-AppPackagesRead
    $settingsLeft = Remove-SettingsWindow
    Restore-WindowsCtrlShift
    Remove-Item $ModeFile -Force -ErrorAction SilentlyContinue
    Unregister-All
    $later = 0
    foreach ($dir in $Dest, $Dest32) {
        if (-not (Test-Path $dir)) { continue }
        $left = if ($dir -eq $Dest) { $settingsLeft } else { 0 }
        Get-ChildItem $dir -Filter 'wingosen-tsf*.dll' -ErrorAction SilentlyContinue |
            ForEach-Object { if (-not (Remove-FileOrLater $_.FullName)) { $left++ } }
        if ($left -eq 0) { Remove-Item $dir -Force -ErrorAction SilentlyContinue }
        else { [void][Wingosen.Native]::MoveFileEx($dir, [NullString]::Value, 4) }
        $later += $left
    }
    if ($later -gt 0) {
        Write-Host "$later file(s) are still loaded by running apps; Windows deletes them at the next restart."
    }
    Write-Host "$AppName removed."
} catch {
    Write-Host "Uninstall failed: $_" -ForegroundColor Red
}
if (-not $env:WINGOSEN_QUIET) { Read-Host 'Press Enter to close' }
