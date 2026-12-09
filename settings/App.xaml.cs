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
            // For the VM tests: "--set <name> <value> [result file]" saves one
            // setting through the same path as the window, without showing it.
            if (e.Args.Length >= 3 && e.Args[0] == "--set")
            {
                string result;
                try
                {
                    Store.Set(e.Args[1], e.Args[2]);
                    result = "saved";
                }
                catch (Exception ex)
                {
                    result = "failed: " + ex.Message;
                }
                if (e.Args.Length >= 4) File.WriteAllText(e.Args[3], result);
                Shutdown(result == "saved" ? 0 : 1);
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
