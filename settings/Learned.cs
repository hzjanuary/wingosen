using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;

namespace NgoSen.Settings
{
    /// What Đoán dấu learned, kept in files the input method owns. The window
    /// asks the installed input method's DLL to forget it, so the forget
    /// follows the same locking and marking every app reads.
    static class Learned
    {
        /// OldBuild: the installed input method is from before the function.
        /// Elevated: this window runs as administrator, which leaves the files alone.
        public enum Result { Done, Failed, NotInstalled, OldBuild, NotThere, Elevated }

        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int ForgetFn();

        [UnmanagedFunctionPointer(CallingConvention.StdCall, CharSet = CharSet.Unicode)]
        delegate int WordsFn([Out] char[] output, int capacity);

        [UnmanagedFunctionPointer(CallingConvention.StdCall, CharSet = CharSet.Unicode)]
        delegate int TextFn([In] char[] text, int length);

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

        /// The learned words the guessing table lacks, with how often each
        /// counts. Opens the files and waits for their lock: call it off the
        /// UI thread.
        public static Result Words(out List<KeyValuePair<string, ulong>> words)
        {
            words = new List<KeyValuePair<string, ulong>>();
            var read = Read("NgoSenLearnedWords", out var text);
            if (read != Result.Done) return read;
            foreach (var line in text.Split(new[] { '\n' }, StringSplitOptions.RemoveEmptyEntries))
            {
                var tab = line.IndexOf('\t');
                // Not an empty list: that would say nothing was learned.
                if (tab <= 0 || !ulong.TryParse(line.Substring(tab + 1), NumberStyles.None, CultureInfo.InvariantCulture, out var count))
                    return Result.Failed;
                words.Add(new KeyValuePair<string, ulong>(line.Substring(0, tab), count));
            }
            return Result.Done;
        }

        /// Everything learned, as text for a backup. Waits as `Words` does.
        public static Result Text(out string text) => Read("NgoSenLearnedText", out text);

        static Result Read(string function, out string text)
        {
            text = "";
            if (!InputMethodDll.Installed) return Result.NotInstalled;
            var read = InputMethodDll.Proc<WordsFn>(function);
            if (read == null) return Result.OldBuild;
            var buffer = new char[8192];
            var n = read(buffer, buffer.Length);
            // An app may learn more between the two calls.
            for (int again = 0; n > buffer.Length && again < 3; again++)
            {
                buffer = new char[n + 1024];
                n = read(buffer, buffer.Length);
            }
            if (n == -3) return Result.Elevated;
            if (n < 0 || n > buffer.Length) return Result.Failed;
            text = new string(buffer, 0, n);
            return Result.Done;
        }

        /// Adds a backup's learned words to those here. Waits as `Words` does.
        public static Result TakeIn(string text)
        {
            EnsureFolder();
            if (!InputMethodDll.Installed) return Result.NotInstalled;
            var take = InputMethodDll.Proc<TextFn>("NgoSenTakeInLearned");
            if (take == null) return Result.OldBuild;
            switch (take(text.ToCharArray(), text.Length))
            {
                case 0: return Result.Done;
                case 4: return Result.Elevated;
                default: return Result.Failed;
            }
        }

        /// Forgets one word. Waits as `Words` does.
        public static Result ForgetWord(string word)
        {
            if (!InputMethodDll.Installed) return Result.NotInstalled;
            var forget = InputMethodDll.Proc<TextFn>("NgoSenForgetWord");
            if (forget == null) return Result.OldBuild;
            switch (forget(word.ToCharArray(), word.Length))
            {
                case 0: return Result.Done;
                case 3: return Result.NotThere;
                case 4: return Result.Elevated;
                default: return Result.Failed;
            }
        }
    }
}
