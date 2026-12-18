using System;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;

namespace NgoSen.Settings
{
    /// Whether Ngó Sen types Vietnamese now, as the tray icon shows it. The
    /// tray program knows the state and does the switching: this asks it.
    sealed class TypingState
    {
        // Must match crates/ngosen-tray/src/app.rs.
        const int Ask = 0x8000 + 0x103, State = 0x8000 + 0x104, Set = 0x8000 + 0x105;

        readonly Action<bool?, bool> changed;
        readonly DispatcherTimer retry = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(500) };
        readonly DispatcherTimer settle = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(150) };
        HwndSource source;
        int unanswered;
        bool on, failed;

        /// `changed` gets the state, null while the tray program is not there,
        /// and whether a switch asked for here failed.
        public TypingState(Action<bool?, bool> changed)
        {
            this.changed = changed;
            retry.Tick += (_, _) => Send();
            // An app still switching reports its old keyboard for a moment.
            settle.Tick += (_, _) => { settle.Stop(); this.changed(on, failed); failed = false; };
        }

        public void Start(Window window)
        {
            if (source != null) return;
            source = PresentationSource.FromVisual(window) as HwndSource;
            source?.AddHook(Hook);
            unanswered = 0;
            Send();
        }

        public void Stop()
        {
            retry.Stop();
            settle.Stop();
            source?.RemoveHook(Hook);
            source = null;
        }

        /// Asks again: the tray program may have been closed or started since.
        public void Refresh()
        {
            if (source != null) Send();
        }

        public void Switch(bool to)
        {
            // Not what was told before this.
            settle.Stop();
            if (source == null || !PostMessage(TrayProgram.Window, Set, (IntPtr)(to ? 1 : 0), source.Handle)) Send();
        }

        // Until it answers: it may be starting along with this window.
        void Send()
        {
            var tray = TrayProgram.Window;
            if (tray != IntPtr.Zero) PostMessage(tray, Ask, source.Handle, IntPtr.Zero);
            if (unanswered++ >= 2) changed(null, false);
            retry.Start();
        }

        IntPtr Hook(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
        {
            if (msg != State) return IntPtr.Zero;
            handled = true;
            retry.Stop();
            unanswered = 0;
            on = wParam != IntPtr.Zero;
            failed |= lParam != IntPtr.Zero;
            settle.Stop();
            settle.Start();
            return IntPtr.Zero;
        }

        [DllImport("user32.dll", EntryPoint = "PostMessageW")]
        static extern bool PostMessage(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam);
    }
}
