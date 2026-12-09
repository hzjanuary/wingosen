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

            single = new Mutex(true, @"Local\NgoSen.Settings", out var first);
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
            new MainWindow().Show();
        }

        /// Ngó Sen's enamel green is this window's accent, whatever accent the
        /// user picked for Windows. High contrast keeps the system's colours.
        static void ApplyAccent()
        {
            var theme = ApplicationThemeManager.GetAppTheme();
            // The selected mode's fill and text change together: each pair is
            // made to be read on the other.
            if (theme == ApplicationTheme.HighContrast)
            {
                Current.Resources["SegmentFillBrush"] = SystemColors.HighlightBrush;
                Current.Resources["OnAccentBrush"] = SystemColors.HighlightTextBrush;
                return;
            }
            var c = theme == ApplicationTheme.Dark ? Color.FromRgb(0x24, 0x7b, 0x6c) : Color.FromRgb(0x1c, 0x6b, 0x5f);
            ApplicationAccentColorManager.Apply(c, c, c, c);
            Current.Resources["SegmentFillBrush"] = new SolidColorBrush(c);
            // The library picks black text on the dark theme's accent (4.1:1);
            // the brand's light text reads at 4.6:1 there and 5.7:1 on the light one.
            Current.Resources["OnAccentBrush"] = new SolidColorBrush(Color.FromRgb(0xf0, 0xf5, 0xee));
        }

        static void BringOtherToFront()
        {
            var me = Process.GetCurrentProcess();
            foreach (var p in Process.GetProcessesByName(me.ProcessName))
            {
                if (p.Id == me.Id || p.MainWindowHandle == IntPtr.Zero) continue;
                ShowWindow(p.MainWindowHandle, 9 /* SW_RESTORE */);
                SetForegroundWindow(p.MainWindowHandle);
                return;
            }
        }

        [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int cmd);
    }
}
