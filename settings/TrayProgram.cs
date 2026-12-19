using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;

namespace NgoSen.Settings
{
    /// The program behind the tray icon.
    static class TrayProgram
    {
        /// Its hidden window, zero when it is not running in this session. Not
        /// its process: short-lived copies save the log or look for updates.
        /// Must match WINDOW_CLASS in crates/ngosen-tray/src/app.rs.
        public static IntPtr Window => FindWindow("NgoSenTray", null);

        /// Opening Ngó Sen brings its icon back after "Thoát Ngó Sen".
        public static void Start()
        {
            var exe = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ngosen-tray.exe");
            if (Window != IntPtr.Zero || !File.Exists(exe)) return;
            // From Explorer, so it gets the user's rights even when this
            // window was opened by an elevated program.
            var explorer = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
            // The window works without the icon: opening it must not fail.
            try { Process.Start(new ProcessStartInfo(explorer, "\"" + exe + "\"") { UseShellExecute = false })?.Dispose(); }
            catch (Win32Exception) { }
        }

        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr FindWindow(string cls, string title);
    }
}
