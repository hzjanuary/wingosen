using System;
using System.IO;
using System.Runtime.InteropServices;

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
            if (!InputMethodDll.Installed) return Result.NotInstalled;
            var forget = InputMethodDll.Proc<ForgetFn>("NgoSenForgetLearned");
            // A build from before this window.
            if (forget == null) return Result.Failed;
            return forget() == 0 ? Result.Done : Result.Failed;
        }
    }
}
