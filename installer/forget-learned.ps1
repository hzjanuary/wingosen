# Forgets what Doan dau learned and the chat abbreviations kept as typed.
# Run by uninstall.cmd as the user, after the elevated uninstall: the files
# are the user's own, and an elevated process should not write where the
# user can redirect it.
. (Join-Path $PSScriptRoot 'common.ps1')
try {
    $problem = Remove-LearnedFiles
    if ($problem) { Write-Host "Learned words not all forgotten: $problem" -ForegroundColor Yellow }
} catch {
    Write-Host "Learned words not forgotten: $_" -ForegroundColor Yellow
}
