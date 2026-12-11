# Forgets what Doan dau learned and the chat abbreviations kept as typed.
# Run by uninstall.cmd as the user, after the elevated uninstall: the files
# are the user's own, and an elevated process should not write where the
# user can redirect it. Exits 1 when not all was forgotten.
. (Join-Path $PSScriptRoot 'common.ps1')
$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host "Learned words not forgotten: run uninstall.cmd without administrator rights." -ForegroundColor Yellow
    exit 1
}
try {
    $problem = Remove-LearnedFiles
} catch {
    $problem = "$_"
}
if ($problem) {
    Write-Host "Learned words not all forgotten: $problem" -ForegroundColor Yellow
    exit 1
}
