using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Media;
using Wpf.Ui.Appearance;

namespace NgoSen.Settings
{
    public partial class App : Application
    {
        static Mutex single;

        protected override void OnStartup(StartupEventArgs e)
        {
            // The tray menu: "--menu-set <name> <value>" or "--menu-toggle
            // <name>" saves without the window and says so only when it fails.
            if (e.Args.Length >= 3 && e.Args[0] == "--menu-set" || e.Args.Length >= 2 && e.Args[0] == "--menu-toggle")
            {
                Shutdown(MenuSave(e.Args[0] == "--menu-toggle", e.Args[1], e.Args.Length >= 3 ? e.Args[2] : null) ? 0 : 1);
                return;
            }

            // For the VM tests: "--set <name> <value> [result file]" saves one
            // setting through the same path as the window, without showing it.
            // "--set-macros <file> [result file]" saves the macro table from a
            // UTF-8 file of "abbreviation<TAB>text" lines the same way.
            if (e.Args.Length >= 3 && e.Args[0] == "--set" || e.Args.Length >= 2 && e.Args[0] == "--set-macros")
            {
                var macros = e.Args[0] == "--set-macros";
                string result;
                try
                {
                    if (macros) Store.SetMacroLines(File.ReadAllLines(e.Args[1], System.Text.Encoding.UTF8));
                    else Store.Set(e.Args[1], e.Args[2]);
                    result = "saved";
                }
                catch (Exception ex)
                {
                    result = "failed: " + ex.Message;
                }
                var resultFile = macros ? (e.Args.Length >= 3 ? e.Args[2] : null) : (e.Args.Length >= 4 ? e.Args[3] : null);
                if (resultFile != null) File.WriteAllText(resultFile, result);
                Shutdown(result == "saved" ? 0 : 1);
                return;
            }

            // "--report <file>" writes what "Chép thông tin máy" copies.
            if (e.Args.Length >= 2 && e.Args[0] == "--report")
            {
                File.WriteAllText(e.Args[1], Machine.Report(), new System.Text.UTF8Encoding(false));
                Shutdown(0);
                return;
            }

            StartTray();
            single = new Mutex(true, @"Local\NgoSen.Settings-" + Store.User, out var first);
            if (!first)
            {
                BringOtherToFront();
                Shutdown();
                return;
            }

            base.OnStartup(e);
            // Another Windows account than the installer's has no folder,
            // and its apps would learn nothing.
            Learned.EnsureFolder();
            ApplicationThemeManager.ApplySystemTheme(false);
            ApplyAccent();
            ApplicationThemeManager.Changed += (_, _) => ApplyAccent();
            SystemParameters.StaticPropertyChanged += (_, a) =>
            {
                if (a.PropertyName != nameof(SystemParameters.HighContrast)) return;
                ApplicationThemeManager.ApplySystemTheme(false);
                ApplyAccent();
            };
            new MainWindow().Show();
        }

        static readonly System.Collections.Generic.Dictionary<string, string> menuLabels = new()
        {
            ["InputMethod"] = "Kiểu gõ",
            ["OutputCharset"] = "Bảng mã",
            ["Macros"] = "Gõ tắt",
            ["CapitalizeMacros"] = "Viết hoa theo chữ tắt",
            ["AutoNonVnRestore"] = "Tự khôi phục từ gõ sai",
            ["EnableDictionary"] = "Từ điển tuỳ chỉnh",
            [Store.CapitalsCommand] = "Tự viết hoa",
            ["AutoCapitalizeAfterPunctuation"] = "Viết hoa sau dấu câu",
            ["CapitalizeStartOfText"] = "Viết hoa đầu dòng",
        };

        /// Saves a choice from the tray menu. A toggle flips the value read
        /// here, so two quick clicks give two flips.
        static bool MenuSave(bool toggle, string name, string value)
        {
            var old = toggle && Store.IsOldCapital(name);
            var label = menuLabels.TryGetValue(name, out var l) ? l : name;
            // Started from a packaged app, a copy that kept its package would
            // write to that package's private registry, where the value would
            // hide later changes from it.
            if (HasPackage())
            {
                Say($"Không lưu được “{label}” từ ứng dụng này. Hãy đổi trong cửa sổ Cài đặt của Ngó Sen.", true);
                return false;
            }
            // Saves from quick clicks run one after another, each reading the
            // value the one before wrote.
            // Messages wait until the lock is given back.
            string message = null;
            var error = true;
            using (var turn = new Mutex(false, @"Local\NgoSen.MenuSave-" + Store.User))
            {
                bool held;
                try { held = turn.WaitOne(10000); } catch (AbandonedMutexException) { held = true; }
                if (!held) message = $"Không lưu được “{label}”: một lần lưu trước chưa xong. Hãy thử lại.";
                else
                {
                    try
                    {
                        bool? applied = null;
                        if (old) applied = Store.FlipOldCapital(name);
                        else
                        {
                            if (name == Store.CapitalsCommand) name = Store.Capitals;
                            if (toggle) value = Store.Get(name) == "0" ? "1" : "0";
                            if (Store.Get(name) != value) applied = Store.Set(name, value).Applied;
                        }
                        if (applied != null)
                        {
                            if (applied == false)
                            {
                                message = $"Đã lưu “{label}”. Các ứng dụng đang mở sẽ dùng nó khi mở lại.";
                                error = false;
                            }
                            TellOpenWindow();
                        }
                    }
                    catch (Exception ex) when (ex is ArgumentException || Store.IsWriteError(ex))
                    {
                        message = $"Không lưu được “{label}”: Windows không cho ghi cài đặt.";
                    }
                    finally
                    {
                        turn.ReleaseMutex();
                    }
                }
            }
            if (message != null) Say(message, error);
            return message == null || !error;
        }

        // No window owns it: DefaultDesktopOnly keeps it in front of the app
        // the menu was opened from.
        static void Say(string text, bool error) =>
            MessageBox.Show(text, "Ngó Sen", MessageBoxButton.OK, error ? MessageBoxImage.Warning : MessageBoxImage.Information,
                MessageBoxResult.OK, MessageBoxOptions.DefaultDesktopOnly);

        static bool HasPackage()
        {
            var len = 0;
            // APPMODEL_ERROR_NO_PACKAGE (15700) when the process has none.
            return GetCurrentPackageFullName(ref len, null) != 15700;
        }

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern int GetCurrentPackageFullName(ref int length, System.Text.StringBuilder name);

        /// Ngó Sen's enamel green is this window's accent, whatever accent the
        /// user picked for Windows. High contrast keeps the system's colours.
        static void ApplyAccent()
        {
            var theme = ApplicationThemeManager.GetAppTheme();
            if (SystemParameters.HighContrast && theme != ApplicationTheme.HighContrast)
            {
                // Applying it raises Changed, which comes back here.
                ApplicationThemeManager.Apply(ApplicationTheme.HighContrast, Wpf.Ui.Controls.WindowBackdropType.None, false);
                return;
            }
            if (theme == ApplicationTheme.HighContrast) return;
            var c = theme == ApplicationTheme.Dark ? Color.FromRgb(0x24, 0x7b, 0x6c) : Color.FromRgb(0x1c, 0x6b, 0x5f);
            ApplicationAccentColorManager.Apply(c, c, c, c);
        }

        /// Lets an open settings window show a menu save. The save stands if
        /// this fails: the window reads its page again when activated.
        static void TellOpenWindow()
        {
            try
            {
                if (EventWaitHandle.TryOpenExisting(Store.ChangedEvent, out var changed))
                    using (changed) changed.Set();
            }
            catch (Exception) { }
        }

        /// Opening Ngó Sen from the Start menu brings its icon back after
        /// "Thoát Ngó Sen". A running copy makes a second one end at once.
        static void StartTray()
        {
            var exe = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ngosen-tray.exe");
            if (!File.Exists(exe)) return;
            // The window works without the icon: opening it must not fail.
            try { Process.Start(new ProcessStartInfo(exe) { UseShellExecute = false })?.Dispose(); }
            catch (System.ComponentModel.Win32Exception) { }
        }

        static void BringOtherToFront()
        {
            var me = Process.GetCurrentProcess();
            foreach (var p in Process.GetProcessesByName(me.ProcessName))
            {
                if (p.Id == me.Id || p.MainWindowHandle == IntPtr.Zero || p.SessionId != me.SessionId) continue;
                // Another user's copy cannot be opened for its start time.
                try { _ = p.StartTime; } catch { continue; }
                ShowWindow(p.MainWindowHandle, 9 /* SW_RESTORE */);
                SetForegroundWindow(p.MainWindowHandle);
                return;
            }
        }

        [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int cmd);
    }
}
