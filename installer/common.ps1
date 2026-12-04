$ErrorActionPreference = 'Stop'
$Clsid = '{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}'
$ProfileId = '{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}'
$Tip = "042A:$Clsid$ProfileId"
$Dest = Join-Path $env:ProgramFiles 'wingosen'

function Get-RegisteredDll {
    $key = "Registry::HKEY_CLASSES_ROOT\CLSID\$Clsid\InprocServer32"
    if (Test-Path $key) { (Get-ItemProperty $key).'(default)' }
}

function Invoke-Regsvr32([string]$dll, [switch]$Unregister) {
    $argList = @('/s')
    if ($Unregister) { $argList += '/u' }
    $p = Start-Process "$env:SystemRoot\System32\regsvr32.exe" -ArgumentList ($argList + "`"$dll`"") -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "regsvr32 $argList $dll failed with exit code $($p.ExitCode)" }
}

function Remove-TipFromUser {
    $list = Get-WinUserLanguageList
    $changed = $false
    foreach ($lang in $list) {
        $match = @($lang.InputMethodTips | Where-Object { $_ -ieq $Tip })
        foreach ($m in $match) { [void]$lang.InputMethodTips.Remove($m); $changed = $true }
    }
    # A language left without any input method cannot stay in the list.
    $empty = @($list | Where-Object { $_.InputMethodTips.Count -eq 0 })
    foreach ($e in $empty) { [void]$list.Remove($e) }
    if ($changed) { Set-WinUserLanguageList $list -Force }
}

function Remove-OldFiles {
    # Files still loaded in a running app cannot be deleted; they go on the next run.
    Get-ChildItem $Dest -Filter 'wingosen-tsf-*.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -ne (Get-RegisteredDll) } |
        ForEach-Object { Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue }
}
