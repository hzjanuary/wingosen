namespace NgoSen.Settings
{
    /// Puts Ngó Sen back on the language list after the user, or Windows, took
    /// it off. Other keyboards stay as they are, unlike at install.
    static class KeyboardAdding
    {
        const int AddedVietnamese = 3;

        // As Add-TipToUser in installer/common.ps1 where Vietnamese is gone: the
        // keyboards saved for the uninstaller went with it, and a new language
        // comes with Windows' own keyboard. No double quotes: it goes on a
        // command line.
        const string Script = @"
$ErrorActionPreference = 'Stop'
try {
    $ours = '" + ExtraKeyboards.NgoSen + @"'
    $saveKey = 'HKCU:\Software\NgoSen\WindowsInputMethods'
    $code = 0
    $list = Get-WinUserLanguageList
    $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
    if (-not $vi) {
        if (Test-Path $saveKey) { Remove-Item $saveKey -Recurse -Force }
        $list.Add('vi')
        $vi = $list | Where-Object { $_.LanguageTag -eq 'vi' } | Select-Object -First 1
        $vi.InputMethodTips.Clear()
        $code = 3
    }
    if ($vi.InputMethodTips -inotcontains $ours) { $vi.InputMethodTips.Add($ours) }
    Set-WinUserLanguageList $list -Force
    exit $code
} catch { exit 1 }";

        /// Whether it is back. Blocks until Windows has answered: not for the
        /// window's thread.
        public static bool Run()
        {
            var code = KeyboardRemoval.RunScript(Script);
            // At once: whatever fails later must not hide the restart.
            if (code == AddedVietnamese) Machine.SetSignInPending();
            // Windows' own record, not the script's word.
            return (code == 0 || code == AddedVietnamese) && Machine.InUserList();
        }
    }
}
