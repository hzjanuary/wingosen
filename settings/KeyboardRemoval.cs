using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    /// Takes other Vietnamese keyboards off the language list, as
    /// Add-TipToUser in installer/common.ps1 does.
    static class KeyboardRemoval
    {
        // The list is read again here and decides: the page may be old. Saved
        // before the list changes, added to what the installer saved, so that
        // uninstalling brings back all of them. The plain US entry comes from
        // Windows and is saved only when the user made it the default.
        // No double quotes: the script is one quoted argument.
        const string Script = @"
$ErrorActionPreference = 'Stop'
try {
    $ours = '" + ExtraKeyboards.NgoSen + @"'
    $plain = '" + ExtraKeyboards.Plain + @"'
    $saveKey = 'HKCU:\Software\NgoSen\WindowsInputMethods'
    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi -or $vi.InputMethodTips -inotcontains $ours) { exit 2 }
    if (-not ($list | Where-Object { $_.LanguageTag -ne 'vi' -and $_.InputMethodTips.Count -gt 0 })) { exit 2 }
    $others = @($vi.InputMethodTips | Where-Object { $_ -ilike '042A:*' -and $_ -ine $ours })
    $default = [string](Get-ItemProperty 'HKCU:\Control Panel\International\User Profile').InputMethodOverride
    $keep = @($others | Where-Object { $_ -ine $plain -or $_ -ieq $default })
    if ($keep.Count -gt 0) {
        if (-not (Test-Path $saveKey)) { New-Item $saveKey -Force | Out-Null }
        $saved = @((Get-ItemProperty $saveKey).Removed | Where-Object { $_ })
        $all = $saved + @($keep | Where-Object { $saved -inotcontains $_ })
        Set-ItemProperty $saveKey 'Removed' ([string[]]$all) -Type MultiString
        if ($keep -icontains $default) { Set-ItemProperty $saveKey 'Default' $default -Type String }
    }
    foreach ($o in $others) { [void]$vi.InputMethodTips.Remove($o) }
    if ($others.Count -gt 0) { Set-WinUserLanguageList $list -Force }
    if ($default -and $others -icontains $default) { Set-WinDefaultInputMethodOverride -InputTip $ours }
    exit 0
} catch { exit 1 }";

        /// Whether they are gone. Blocks until Windows has answered, however
        /// long: not for the window's thread. Never stopped halfway, which could
        /// leave the default on a keyboard no longer in the list.
        public static bool Run(List<string> tips)
        {
            if (RunScript(Script) != 0) return false;
            // Windows' own record, not the script's word.
            var left = Machine.OtherKeyboards().Found.Where(f => string.Equals(f.Language, "vi", StringComparison.OrdinalIgnoreCase)).Select(f => f.Tip);
            var still = left.Append(Registry.GetValue(@"HKEY_CURRENT_USER\Control Panel\International\User Profile", "InputMethodOverride", null) as string);
            return !still.Any(t => tips.Contains(t, StringComparer.OrdinalIgnoreCase));
        }

        /// The script's exit code; null when PowerShell did not start.
        internal static int? RunScript(string script)
        {
            var exe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), @"WindowsPowerShell\v1.0\powershell.exe");
            try
            {
                using (var p = Process.Start(new ProcessStartInfo(exe,
                    "-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"" + script + "\"")
                    { UseShellExecute = false, CreateNoWindow = true }))
                {
                    p.WaitForExit();
                    return p.ExitCode;
                }
            }
            catch (Win32Exception) { return null; }
        }
    }
}
