. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Remove-TipFromUser
    Remove-TestSettings
    $dll = Get-RegisteredDll
    if ($dll -and (Test-Path $dll)) { Invoke-Regsvr32 $dll -Unregister }
    $later = 0
    Get-ChildItem $Dest -Filter 'wingosen-tsf-*.dll' -ErrorAction SilentlyContinue |
        ForEach-Object { if (-not (Remove-FileOrLater $_.FullName)) { $later++ } }
    if ($later -eq 0) { Remove-Item $Dest -Force -ErrorAction SilentlyContinue }
    else {
        [void][Wingosen.Native]::MoveFileEx($Dest, [NullString]::Value, 4)
        Write-Host "$later file(s) are still loaded by running apps; Windows deletes them at the next restart."
    }
    Write-Host 'wingosen removed.'
} catch {
    Write-Host "Uninstall failed: $_" -ForegroundColor Red
}
if (-not $env:WINGOSEN_QUIET) { Read-Host 'Press Enter to close' }
