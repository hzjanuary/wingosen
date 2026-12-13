using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    /// The installed input method's DLL, loaded into the window for the
    /// functions it exports to it, so the window follows the same rules as
    /// every app.
    static class InputMethodDll
    {
        [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr LoadLibraryExW(string path, IntPtr file, uint flags);

        [DllImport("kernel32", CharSet = CharSet.Ansi, ExactSpelling = true)]
        static extern IntPtr GetProcAddress(IntPtr module, string name);

        // Resolves the DLL's own imports from its folder.
        const uint LoadWithAlteredSearchPath = 0x8;

        public static bool Installed => File.Exists(Path() ?? "");

        // The DLL registered for this process's bitness: a 64-bit window
        // cannot load the 32-bit one.
        static string Path() => Machine.RegisteredDll(Environment.Is64BitProcess ? RegistryView.Registry64 : RegistryView.Registry32);

        /// The exported function as a delegate; null when the input method is
        /// not installed or is a build from before the function.
        public static T Proc<T>(string name) where T : Delegate
        {
            var dll = Path();
            if (string.IsNullOrEmpty(dll) || !File.Exists(dll)) return null;
            // Kept loaded: the input method never unloads.
            var module = LoadLibraryExW(dll, IntPtr.Zero, LoadWithAlteredSearchPath);
            if (module == IntPtr.Zero) return null;
            var proc = GetProcAddress(module, name);
            return proc == IntPtr.Zero ? null : (T)Marshal.GetDelegateForFunctionPointer(proc, typeof(T));
        }
    }
}
