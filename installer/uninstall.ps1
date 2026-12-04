. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Remove-TipFromUser
    $dll = Get-RegisteredDll
    if ($dll -and (Test-Path $dll)) { Invoke-Regsvr32 $dll -Unregister }
    Get-ChildItem $Dest -Filter 'wingosen-tsf-*.dll' -ErrorAction SilentlyContinue |
        ForEach-Object { Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue }
    $left = @(Get-ChildItem $Dest -ErrorAction SilentlyContinue)
    if ($left.Count -eq 0) { Remove-Item $Dest -Force -ErrorAction SilentlyContinue }
    else { Write-Host "Some files are still in use and stay in $Dest until the apps using them close." }
    Write-Host 'wingosen removed.'
} catch {
    Write-Host "Uninstall failed: $_" -ForegroundColor Red
}
if (-not $env:WINGOSEN_QUIET) { Read-Host 'Press Enter to close' }
