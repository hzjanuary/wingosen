$ErrorActionPreference = 'Stop'
$Clsid = '{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}'
$ProfileId = '{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}'
$Tip = "042A:$Clsid$ProfileId"
$Dest = Join-Path $env:ProgramFiles 'wingosen'
# 32-bit apps (WPS Office, older tools) load only a 32-bit DLL, registered in
# the 32-bit view of the registry by the 32-bit regsvr32.
$Dest32 = Join-Path ${env:ProgramFiles(x86)} 'wingosen'
$Regsvr32x86 = "$env:SystemRoot\SysWOW64\regsvr32.exe"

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

function Get-RegisteredDll([switch]$X86) {
    $view = if ($X86) { 'WOW6432Node\' } else { '' }
    $key = "Registry::HKEY_LOCAL_MACHINE\SOFTWARE\Classes\${view}CLSID\$Clsid\InprocServer32"
    if (Test-Path $key) { (Get-ItemProperty $key).'(default)' }
}

function Invoke-Regsvr32([string]$dll, [switch]$Unregister, [switch]$X86) {
    $argList = @('/s')
    if ($Unregister) { $argList += '/u' }
    $exe = if ($X86) { $Regsvr32x86 } else { "$env:SystemRoot\System32\regsvr32.exe" }
    $p = Start-Process $exe -ArgumentList ($argList + "`"$dll`"") -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "regsvr32 $argList $dll failed with exit code $($p.ExitCode)" }
}

# Both DLLs register the same input profile: unregistering either removes it.
function Unregister-All {
    $old32 = Get-RegisteredDll -X86
    if ($old32 -and (Test-Path $old32)) { Invoke-Regsvr32 $old32 -Unregister -X86 }
    $old = Get-RegisteredDll
    if ($old -and (Test-Path $old)) { Invoke-Regsvr32 $old -Unregister }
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

# Paths Windows deletes or renames at the next restart, queued by an earlier
# install or uninstall while an app still had the file loaded. Read only:
# other programs keep their own entries there.
function Get-PendingRestartPaths {
    $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager'
    $ops = (Get-ItemProperty $key -Name PendingFileRenameOperations -ErrorAction SilentlyContinue).PendingFileRenameOperations
    # Entries read '\??\C:\...', on Windows 11 with a prefix: '*1\??\C:\...'.
    @($ops | Where-Object { $_ } | ForEach-Object { $_ -replace '^[^\\]*\\\?\?\\', '' })
}

# Where to copy a new DLL. Not over a file of the same name, which may still
# be loaded, nor onto a path queued for deletion at the next restart: Windows
# would delete the new file in its place, even when the old one is gone.
function Get-FreeDllPath([string]$dir, [string]$name) {
    $pending = Get-PendingRestartPaths
    $stem = [IO.Path]::GetFileNameWithoutExtension($name)
    $path = Join-Path $dir $name
    $n = 2
    while ((Test-Path $path) -or ($pending -contains $path)) {
        $path = Join-Path $dir "$stem-$n.dll"
        $n++
    }
    $path
}

function Remove-OldFiles {
    $current = @((Get-RegisteredDll), (Get-RegisteredDll -X86))
    foreach ($dir in $Dest, $Dest32) {
        Get-ChildItem $dir -Filter 'wingosen-tsf*.dll' -ErrorAction SilentlyContinue |
            Where-Object { $current -notcontains $_.FullName } |
            ForEach-Object { [void](Remove-FileOrLater $_.FullName) }
    }
}
