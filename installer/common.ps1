$ErrorActionPreference = 'Stop'
$Clsid = '{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}'
$ProfileId = '{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}'
$Tip = "042A:$Clsid$ProfileId"
$Dest = Join-Path $env:ProgramFiles 'wingosen'

Add-Type -Namespace Wingosen -Name Native -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool MoveFileEx(string existing, string target, int flags);
'@

# The ways of typing that are still behind switches in the service, turned on
# for test installs. Measured 6/6 in Notepad, Notepad++, VS Code, Edge,
# Obsidian, MarkText, Electron, Windows Terminal and Alacritty.
$SettingsKey = 'HKCU:\Software\wingosen'
$TestSettings = [ordered]@{
    Transitory       = 'messagechars'
    Route            = 'emulated'
    IgnoreAfterCaret = 1
    Console          = 'del'
    ConsoleProcs     = 'alacritty.exe'
    # JetBrains IDEs draw a composition slowly: words are kept from the keys.
    RememberProcs    = 'idea64.exe pycharm64.exe webstorm64.exe phpstorm64.exe goland64.exe clion64.exe rider64.exe rubymine64.exe datagrip64.exe rustrover64.exe studio64.exe'
}

function Set-TestSettings {
    # New-Item -Force on an existing key would wipe the user's other values.
    if (-not (Test-Path $SettingsKey)) { New-Item $SettingsKey | Out-Null }
    foreach ($name in $TestSettings.Keys) {
        $value = $TestSettings[$name]
        $type = if ($value -is [int]) { 'DWord' } else { 'String' }
        Set-ItemProperty $SettingsKey $name $value -Type $type
    }
}

function Remove-TestSettings {
    foreach ($name in $TestSettings.Keys) {
        Remove-ItemProperty $SettingsKey $name -ErrorAction SilentlyContinue
    }
}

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

function Add-TipToUser {
    # Set-WinUserLanguageList is what persists the list on Windows 10/11;
    # InstallLayoutOrTip only changes the running session.
    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi) {
        $list.Add('vi')
        $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
        # A new language comes with the Windows Vietnamese keyboard; keep only wingosen.
        $vi.InputMethodTips.Clear()
    }
    if (-not ($vi.InputMethodTips | Where-Object { $_ -ieq $Tip })) { $vi.InputMethodTips.Add($Tip) }
    Set-WinUserLanguageList $list -Force
}

function Remove-TipFromUser {
    $list = Get-WinUserLanguageList
    $changed = $false
    $emptied = @()
    foreach ($lang in $list) {
        $match = @($lang.InputMethodTips | Where-Object { $_ -ieq $Tip })
        foreach ($m in $match) { [void]$lang.InputMethodTips.Remove($m); $changed = $true }
        # Only a language that wingosen alone kept in the list goes with it.
        if ($match.Count -gt 0 -and $lang.InputMethodTips.Count -eq 0) { $emptied += $lang }
    }
    foreach ($e in $emptied) { [void]$list.Remove($e) }
    if ($changed) { Set-WinUserLanguageList $list -Force }
}

# Deletes a file now, or at the next restart when a running app still has it loaded.
function Remove-FileOrLater([string]$path) {
    Remove-Item $path -Force -ErrorAction SilentlyContinue
    if (Test-Path $path) {
        # MOVEFILE_DELAY_UNTIL_REBOOT
        [void][Wingosen.Native]::MoveFileEx($path, [NullString]::Value, 4)
        return $false
    }
    return $true
}

function Remove-OldFiles {
    $current = Get-RegisteredDll
    Get-ChildItem $Dest -Filter 'wingosen-tsf-*.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -ne $current } |
        ForEach-Object { [void](Remove-FileOrLater $_.FullName) }
}
