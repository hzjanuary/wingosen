using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    /// What the check page and the copied report say about this machine.
    /// Nothing here reads typed text: the log lines taken are the input
    /// method's own focus events, matched to a fixed shape.
    static class Machine
    {
        // Same as $Clsid and $ProfileId in installer/common.ps1.
        const string Clsid = "{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}";
        const string ProfileId = "{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}";
        const short Vietnamese = 0x042A;
        // ALL APPLICATION PACKAGES.
        const string AppPackagesSid = "S-1-15-2-1";

        public static string LogFolder =>
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NgoSen");
        // Not tsf.log: the first test builds wrote words into that one.
        public static string LogFile => Path.Combine(LogFolder, "ime.log");
        // ime.log set aside past 5 MB by the input method and the tray.
        public static string OldLogFile => Path.Combine(LogFolder, "ime.old.log");

        internal static string RegisteredDll(RegistryView view)
        {
            try
            {
                using (var hklm = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, view))
                using (var k = hklm.OpenSubKey($@"SOFTWARE\Classes\CLSID\{Clsid}\InprocServer32"))
                    return k?.GetValue(null) as string;
            }
            catch (Exception e) when (Store.IsWriteError(e))
            {
                return null;
            }
        }

        // A reinstall over a DLL still loaded names the new one "-2", "-3"...
        static readonly Regex DllName = new Regex(@"ngosen-tsf-(?<version>[0-9.]+)-(?<stamp>[0-9]{12})(-[0-9]+)?\.dll$", RegexOptions.IgnoreCase);

        /// "1.0.0" and the build stamp (UTC yyyyMMddHHmm) from the registered
        /// DLL's name; the window's own version when none is registered.
        public static (string Version, string Stamp) Version()
        {
            var m = DllName.Match(RegisteredDll(RegistryView.Registry64) ?? "");
            if (m.Success) return (m.Groups["version"].Value, m.Groups["stamp"].Value);
            var own = typeof(Machine).Assembly.GetName().Version;
            return ($"{own.Major}.{own.Minor}.{own.Build}", null);
        }

        /// The build day in the user's time, for the about page.
        public static string BuildDay(string stamp) =>
            DateTime.TryParseExact(stamp, "yyyyMMddHHmm", CultureInfo.InvariantCulture,
                DateTimeStyles.AssumeUniversal, out var t)
                ? t.ToLocalTime().ToString("dd/MM/yyyy", CultureInfo.InvariantCulture)
                : null;

        public static List<Check> Checks()
        {
            var registered = Registered();
            var checks = new List<Check> { registered, InKeyboardList(registered.Ok) };
            checks.Add(CtrlShiftSwitches());
            checks.Add(TrayRunning());
            checks.Add(AppContainersRead());
            checks.Add(NoOtherVietnameseKeyboard(checks[0].Ok && checks[1].Ok));
            checks.Add(NoOtherVietnameseApp());
            if (SignInPending()) checks.Insert(0, Check.SignIn());
            return checks;
        }

        /// The installer's note that Windows' own Vietnamese layout is still
        /// loaded (Update-SignInPending in installer/common.ps1), in a volatile
        /// key that goes at sign-out.
        static bool SignInPending()
        {
            using (var pending = Registry.CurrentUser.OpenSubKey(SignInKey))
                return pending != null;
        }

        /// The same note, for a Vietnamese added from this window.
        internal static void SetSignInPending() =>
            Registry.CurrentUser.CreateSubKey(SignInKey, true, RegistryOptions.Volatile).Dispose();

        /// Whether the session has Windows' own Vietnamese layout, whose number
        /// row types Vietnamese letters.
        internal static bool StockLayoutLoaded()
        {
            var layouts = new IntPtr[64];
            var count = GetKeyboardLayoutList(layouts.Length, layouts);
            return layouts.Take(count).Any(l => (uint)l.ToInt64() == 0x042A042A);
        }

        [DllImport("user32.dll")]
        static extern int GetKeyboardLayoutList(int count, IntPtr[] layouts);

        const string SignInKey = @"Software\NgoSen\SignInPending";

        /// Other Vietnamese keyboards in the user's list (Windows' own Telex or
        /// Number Key, its Vietnamese layout): the installer takes them off, but
        /// Windows' Settings can add them back.
        internal static ExtraKeyboards OtherKeyboards()
        {
            var list = new List<(string, string[])>();
            using (var profile = Registry.CurrentUser.OpenSubKey(@"Control Panel\International\User Profile"))
            {
                // Only the languages in the list: a removed one can leave its key behind.
                if (profile?.GetValue("Languages") is string[] languages)
                    foreach (var name in languages)
                        using (var lang = profile.OpenSubKey(name))
                            if (lang != null) list.Add((name, lang.GetValueNames()));
            }
            return new ExtraKeyboards(list);
        }

        /// `installed`: Ngó Sen itself works, so taking the others off leaves
        /// a Vietnamese keyboard.
        static Check NoOtherVietnameseKeyboard(bool installed)
        {
            var others = OtherKeyboards();
            var removable = installed ? others.Removable : new List<string>();
            return new Check
            {
                Title = "Không có bàn phím tiếng Việt khác",
                InstallerFixes = false,
                Ok = others.Found.Count == 0,
                Detail = others.Detail(removable.Count > 0),
                Report = others.Report(),
                Removable = removable,
            };
        }

        // Vietnamese typing programs that hook every key: with Ngo Sen on,
        // a word gets its marks twice. File names without ".exe".
        static readonly string[] VietnameseApps =
            { "UniKeyNT", "UniKey", "EVKey64", "EVKey32", "EVKey", "OpenKey64", "OpenKey32", "OpenKey", "GoTiengViet", "GoTiengViet64" };

        static Check NoOtherVietnameseApp()
        {
            var running = new List<string>();
            // Only this session: a hook in another user's session cannot reach it.
            int session;
            using (var self = Process.GetCurrentProcess()) session = self.SessionId;
            foreach (var p in Process.GetProcesses())
            {
                using (p)
                {
                    if (p.SessionId != session) continue;
                    var hit = VietnameseApps.FirstOrDefault(n => string.Equals(n, p.ProcessName, StringComparison.OrdinalIgnoreCase));
                    if (hit != null && !running.Contains(hit)) running.Add(hit);
                }
            }
            var names = string.Join(", ", running.Select(n => n + ".exe"));
            return new Check
            {
                Title = "Không có bộ gõ tiếng Việt khác đang chạy",
                InstallerFixes = false,
                Ok = running.Count == 0,
                Detail = running.Count == 0
                    ? "Không thấy UniKey, EVKey, OpenKey hay GoTiengViet."
                    : $"Đang chạy {names}: chữ có thể bị thêm dấu hai lần. Tắt nó (và bỏ khởi động cùng Windows) khi dùng Ngó Sen.",
                Report = running.Count == 0 ? "no other Vietnamese typing app" : $"running: {names}",
            };
        }

        static Check Registered()
        {
            var x64 = RegisteredDll(RegistryView.Registry64);
            var x86 = RegisteredDll(RegistryView.Registry32);
            bool Present(string p) => p != null && File.Exists(p);
            var check = new Check { Title = "Bộ gõ đã cài vào Windows" };
            if (Present(x64) && Present(x86))
            {
                check.Ok = true;
                check.Detail = "Cho cả app 64-bit và app 32-bit.";
                check.Report = "registered, 64-bit and 32-bit";
            }
            else if (Present(x64))
            {
                check.Detail = "Thiếu cho app 32-bit như WPS Office: ở đó không gõ được tiếng Việt.";
                check.Report = x86 == null ? "32-bit not registered" : "32-bit file missing";
            }
            else
            {
                check.Detail = "Windows không tìm thấy bộ gõ: app không gõ được tiếng Việt.";
                check.Report = x64 == null ? "64-bit not registered" : "64-bit file missing";
            }
            return check;
        }

        /// `installed`: the input method is registered, so adding it to the list
        /// is all that is missing.
        static Check InKeyboardList(bool installed)
        {
            var check = new Check { Title = "Ngó Sen có trong danh sách bàn phím" };
            // The list Settings shows, and TSF's flag for the profile: an
            // install that failed halfway can leave one without the other.
            bool? enabled = ProfileEnabled();
            var listed = InUserList();
            bool? on = !listed || enabled == false ? false : enabled;
            check.Ok = on == true;
            check.Addable = installed && !listed;
            check.InstallerFixes = !check.Addable;
            check.Detail = on switch
            {
                true => "Chọn được bằng Win+Space hoặc ở thanh tác vụ.",
                false when !listed => "Đã bị gỡ khỏi danh sách bàn phím của Windows, nên không chọn được. Mục Vietnamese của Windows chứa cả Ngó Sen: bỏ mục đó là mất Ngó Sen.",
                false => "Windows đang tắt Ngó Sen trong danh sách bàn phím, nên không chọn được.",
                _ => "Windows không cho biết.",
            };
            check.Report = on switch { true => "in the keyboard list", false => "not in the keyboard list", _ => "keyboard list unknown" };
            return check;
        }

        /// Whether a language in the user's list (what Settings and
        /// Get-WinUserLanguageList show) holds the tip.
        internal static bool InUserList()
        {
            var tip = $"{Vietnamese:X4}:{Clsid}{ProfileId}";
            using (var profile = Registry.CurrentUser.OpenSubKey(@"Control Panel\International\User Profile"))
            {
                // Only the languages in the list: a removed one can leave its key behind.
                if (!(profile?.GetValue("Languages") is string[] languages)) return false;
                foreach (var name in languages)
                    using (var lang = profile.OpenSubKey(name))
                        if (lang?.GetValueNames().Any(v => string.Equals(v, tip, StringComparison.OrdinalIgnoreCase)) == true)
                            return true;
            }
            return false;
        }

        /// Whether the profile is on for this user; null when TSF cannot be asked.
        static bool? ProfileEnabled()
        {
            try
            {
                var profiles = (ITfInputProcessorProfiles)Activator.CreateInstance(
                    Type.GetTypeFromCLSID(new Guid("33C53A50-F456-4884-B049-85FD643ECFED")));
                try
                {
                    var clsid = new Guid(Clsid);
                    var profile = new Guid(ProfileId);
                    profiles.IsEnabledLanguageProfile(ref clsid, Vietnamese, ref profile, out var enabled);
                    return enabled != 0;
                }
                finally
                {
                    Marshal.ReleaseComObject(profiles);
                }
            }
            catch (COMException) { return null; }
            catch (InvalidCastException) { return null; }
        }

        /// The background program the installer starts at sign-in: the warning
        /// about other input methods, and on Windows 10 the move back to Ngo Sen.
        static Check TrayRunning()
        {
            var running = TrayProgram.Window != IntPtr.Zero;
            var exited = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\NgoSen", "TrayExited", 0) is int v && v == 1;
            return new Check
            {
                Title = "Chương trình nền của Ngó Sen đang chạy",
                Ok = running,
                Detail = running
                    ? "Nó báo khi một bộ gõ khác (UniKey, EVKey…) cùng chạy, và trên Windows 10 đưa Win+Space về Ngó Sen."
                    : exited
                    ? "Bạn đã thoát Ngó Sen từ biểu tượng trên khay. Mở lại Ngó Sen từ menu Start để chạy tiếp."
                    : "Chương trình nền chưa chạy. Đăng xuất rồi đăng nhập lại, hoặc cài lại Ngó Sen.",
                InstallerFixes = !exited,
                Report = running ? "tray running" : exited ? "tray exited by the user" : "tray not running",
            };
        }

        static Check CtrlShiftSwitches()
        {
            // As Get-EffectiveHotkey in installer/common.ps1: 2 is Ctrl+Shift.
            // The installer makes it Windows' switch between languages, and
            // takes it from the switch between keyboards of one language.
            bool ok;
            using (var k = Registry.CurrentUser.OpenSubKey(@"Keyboard Layout\Toggle"))
            {
                string Get(string name) => k?.GetValue(name) as string;
                var layout = Get("Layout Hotkey") ?? "2";
                var language = Get("Language Hotkey") ?? Get("Hotkey") ?? "1";
                ok = language == "2" && layout != "2";
            }
            return new Check
            {
                Title = "Ctrl+Shift đổi tiếng Anh và tiếng Việt",
                Ok = ok,
                Detail = ok
                    ? "Bấm Ctrl+Shift để đổi giữa tiếng Anh và Ngó Sen."
                    : "Ctrl+Shift của Windows đang không đổi ngôn ngữ, hoặc đang đổi bàn phím trong cùng một ngôn ngữ. Win+Space vẫn đổi được.",
                Report = ok ? "Ctrl+Shift switches languages" : "Ctrl+Shift not Windows' language switch",
            };
        }

        static Check AppContainersRead()
        {
            // The installer's grant to every app container; a rule for one
            // app alone is not looked at.
            var check = new Check { Title = "Ô tìm kiếm của Start được đọc cài đặt" };
            RegistryRights granted = 0, denied = 0;
            try
            {
                using (var k = Registry.CurrentUser.OpenSubKey(@"Software\NgoSen"))
                {
                    var sid = new SecurityIdentifier(AppPackagesSid);
                    var rules = k?.GetAccessControl().GetAccessRules(true, true, typeof(SecurityIdentifier));
                    foreach (RegistryAccessRule r in rules ?? (System.Collections.IEnumerable)new RegistryAccessRule[0])
                    {
                        // Rights on the key itself, which the input method reads.
                        // In the list's order, as Windows walks it (own rules before
                        // inherited ones): the first rule to settle a right wins.
                        if (!r.IdentityReference.Equals(sid) || (r.PropagationFlags & PropagationFlags.InheritOnly) != 0) continue;
                        if (r.AccessControlType == AccessControlType.Allow) granted |= r.RegistryRights & ~denied;
                        else denied |= r.RegistryRights & ~granted;
                    }
                }
            }
            catch (Exception e) when (Store.IsWriteError(e)) { }
            check.Ok = (granted & RegistryRights.ReadKey) == RegistryRights.ReadKey;
            check.Detail = check.Ok
                ? "Cùng kiểu gõ như các app khác. Gõ tắt thì không có ở đó."
                : "Ô tìm kiếm của Start và vài app khác đang gõ theo cài đặt mặc định.";
            check.Report = check.Ok ? "app containers granted read" : "app containers not granted read";
            return check;
        }

        // One focus event as the input method logs it ("[exe:pid] focus: ...").
        // The fixed character set keeps anything else out of the report.
        // The name is the file name as Windows has it, any printable text.
        static readonly Regex FocusLine = new Regex(
            @"^\[(?<exe>[^\x00-\x1f]{1,260}):(?<pid>[0-9]{1,10})\] (?<what>focus: document (?<doc>yes|no), context (?<ctx>yes|no), [A-Za-z0-9 ,:()_\[\]{}-]{1,300})$");
        // Read at most this much from the end of the log.
        const long LogRead = 64L * 1024 * 1024;

        /// Each app's last focus event with a document, from the end of the
        /// log: how the input method sees its text field.
        /// Each app's newest run as the log shows it: its last focus event
        /// with a text context, else its last focus event. Null when there is
        /// no log to read.
        /// Logs that Store apps keep in their own folders: one that made the
        /// file before the shared one existed keeps writing there.
        /// Each folder's set-aside ime.old.log comes before its ime.log: its
        /// lines are older.
        public static List<string> PrivateLogs()
        {
            var files = new List<string>();
            try
            {
                var packages = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Packages");
                if (Directory.Exists(packages))
                    foreach (var dir in Directory.GetDirectories(packages))
                        foreach (var sub in new[] { @"LocalCache\Local\NgoSen", @"LocalState\NgoSen" })
                            foreach (var name in new[] { "ime.old.log", "ime.log" })
                                if (File.Exists(Path.Combine(dir, sub, name))) files.Add(Path.Combine(dir, sub, name));
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
            return files;
        }

        /// How many Store apps keep their own log: folders, not files.
        public static int PrivateLogApps() =>
            PrivateLogs().Select(Path.GetDirectoryName).Distinct(StringComparer.OrdinalIgnoreCase).Count();

        /// Starts logging from an empty shared file, made before an app
        /// writes so a Store app joins it.
        public static void FreshLog()
        {
            foreach (var file in PrivateLogs().Prepend(LogFile).Prepend(OldLogFile))
                try { File.Delete(file); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
            try
            {
                Directory.CreateDirectory(LogFolder);
                File.Create(LogFile).Dispose();
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
        }

        public static List<string> AppLines()
        {
            // A Store app that once made its own log keeps writing there.
            // The set-aside file first: its lines are older.
            var files = new List<string> { OldLogFile, LogFile };
            files.AddRange(PrivateLogs());
            // Key decisions can fill megabytes between two focus events: the
            // whole log is read, keeping only focus lines.
            var newest = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var read = false;
            var field = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var any = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (var file in files)
            try
            {
                using (var f = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                {
                    read = true;
                    f.Seek(Math.Max(0, f.Length - LogRead), SeekOrigin.Begin);
                    using (var r = new StreamReader(f, new UTF8Encoding(false, false)))
                    {
                        string line;
                        while ((line = r.ReadLine()) != null)
                        {
                            if (line.IndexOf("] focus: document ", StringComparison.Ordinal) < 0) continue;
                            var m = FocusLine.Match(line);
                            if (!m.Success) continue;
                            // A Store app's own log is told apart: its runs cannot be
                            // ordered against the shared log's.
                            var exe = m.Groups["exe"].Value + (file == LogFile || file == OldLogFile ? "" : " (own log)");
                            // One run is one process; the newest is the one first seen
                            // last, so an older one's late events do not take its place.
                            var run = exe + ":" + m.Groups["pid"].Value;
                            if (seen.Add(run)) newest[exe] = run;
                            any[run] = m.Groups["what"].Value;
                            if (m.Groups["doc"].Value == "yes" && m.Groups["ctx"].Value == "yes") field[run] = m.Groups["what"].Value;
                        }
                    }
                }
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
            if (!read) return null;
            var lines = new List<string>();
            foreach (var exe in newest.Keys.OrderBy(e => e, StringComparer.OrdinalIgnoreCase))
            {
                var run = newest[exe];
                lines.Add($"  {exe}: {(field.TryGetValue(run, out var f) ? f : any[run])}");
            }
            return lines;
        }

        static string WindowsLine()
        {
            using (var k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
            {
                var build = k?.GetValue("CurrentBuild") as string ?? "?";
                var ubr = k?.GetValue("UBR") is int u ? $".{u}" : "";
                var display = k?.GetValue("DisplayVersion") as string;
                var name = int.TryParse(build, out var b) && b >= 22000 ? "Windows 11" : "Windows 10";
                var bits = Environment.Is64BitOperatingSystem ? "64-bit" : "32-bit";
                return $"{name} {display} build {build}{ubr}, {bits}, {CultureInfo.CurrentUICulture.Name}".Replace("  ", " ");
            }
        }

        /// The text "Chép thông tin máy" copies: versions, checks, settings,
        /// counts and how each app's field is seen. Never typed text, never
        /// the macro table's lines.
        public static string Report()
        {
            var (version, stamp) = Version();
            var s = new StringBuilder();
            s.AppendLine($"Ngó Sen for Windows {version}" + (stamp == null ? " (no input method registered)" : $" (build {stamp})"));
            s.AppendLine(WindowsLine());
            s.AppendLine("[Checks]");
            foreach (var c in Checks()) s.AppendLine($"  {(c.Ok ? "ok" : "FAIL")}: {c.Report}");
            s.AppendLine("[Settings]");
            foreach (var name in Store.Names()) s.AppendLine($"  {name}: {Store.Get(name)}");
            string count;
            // The macro key may be unreadable (a profile restored under another
            // account); the rest of the report still helps.
            try { count = Store.GetMacroLines().Length.ToString(CultureInfo.InvariantCulture); }
            catch (Exception e) when (Store.IsWriteError(e)) { count = "unreadable"; }
            s.AppendLine($"  Macro lines: {count}");
            s.AppendLine("[Apps, from the log]");
            var apps = AppLines();
            if (apps == null) s.AppendLine("  (no log)");
            else if (apps.Count == 0) s.AppendLine("  (no focus events in the log)");
            else foreach (var line in apps) s.AppendLine(line);
            return s.ToString();
        }

        [ComImport, Guid("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface ITfInputProcessorProfiles
        {
            void Register(ref Guid clsid);
            void Unregister(ref Guid clsid);
            void AddLanguageProfile();
            void RemoveLanguageProfile();
            void EnumInputProcessorInfo();
            void GetDefaultLanguageProfile();
            void SetDefaultLanguageProfile();
            void ActivateLanguageProfile();
            void GetActiveLanguageProfile();
            void GetLanguageProfileDescription();
            void GetCurrentLanguage();
            void ChangeCurrentLanguage();
            void GetLanguageList();
            void EnumLanguageProfiles();
            void EnableLanguageProfile();
            void IsEnabledLanguageProfile(ref Guid clsid, short langid, ref Guid profile, out int enabled);
        }
    }
}
