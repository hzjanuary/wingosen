using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    /// What Đoán dấu learned, kept in files the input method owns. The window
    /// asks the installed input method's DLL to forget it, so the forget
    /// follows the same locking and marking every app reads.
    static class Learned
    {
        public enum Result { Done, Failed, NotInstalled }

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int ForgetFn();

        [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr LoadLibraryExW(string path, IntPtr file, uint flags);

        [DllImport("kernel32", CharSet = CharSet.Ansi, ExactSpelling = true)]
        static extern IntPtr GetProcAddress(IntPtr module, string name);

        // Resolves the DLL's own imports from its folder.
        const uint LoadWithAlteredSearchPath = 0x8;

        /// Makes the folder the input method writes into. Only the installer
        /// made it, for the account that ran it; apps never make it, as one a
        /// packaged app made would be its own copy.
        public static void EnsureFolder()
        {
            try { Directory.CreateDirectory(Machine.LogFolder); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
        }

        /// Forgets what every app learned. Blocks while an app is saving.
        public static Result ForgetAll()
        {
            EnsureFolder();
            // The DLL registered for this process's bitness: a 64-bit window
            // cannot load the 32-bit one.
            var dll = Machine.RegisteredDll(Environment.Is64BitProcess ? RegistryView.Registry64 : RegistryView.Registry32);
            if (string.IsNullOrEmpty(dll) || !File.Exists(dll)) return Result.NotInstalled;
            // Kept loaded: the input method never unloads.
            var module = LoadLibraryExW(dll, IntPtr.Zero, LoadWithAlteredSearchPath);
            if (module == IntPtr.Zero) return Result.Failed;
            var proc = GetProcAddress(module, "NgoSenForgetLearned");
            // A build from before this window.
            if (proc == IntPtr.Zero) return Result.Failed;
            var forget = (ForgetFn)Marshal.GetDelegateForFunctionPointer(proc, typeof(ForgetFn));
            return forget() == 0 ? Result.Done : Result.Failed;
        }
    }
}
