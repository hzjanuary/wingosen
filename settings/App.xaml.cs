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
            // "--set <name> <value> [result file]" saves one setting through the
            // same path as the window, without showing it: the tray menu's
            // "Kiểu gõ" and "Gõ tắt" use it, and so do the VM tests.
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

            var user = System.Security.Principal.WindowsIdentity.GetCurrent().User?.Value ?? "";
            single = new Mutex(true, @"Local\NgoSen.Settings-" + user, out var first);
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
