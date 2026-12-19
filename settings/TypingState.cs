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
        /// Refused: no keyboard to go to, or Windows said no. NotFollowed:
        /// this window kept its keyboard.
        public enum Failure { None = 0, Refused = 1, NotFollowed = 2 }

        // Must match crates/ngosen-tray/src/app.rs.
        const int Ask = 0x8000 + 0x103, State = 0x8000 + 0x104, Set = 0x8000 + 0x105;

        readonly Action<bool?, Failure> changed;
        static readonly TimeSpan Soon = TimeSpan.FromMilliseconds(500), Later = TimeSpan.FromSeconds(2);
        readonly DispatcherTimer retry = new DispatcherTimer { Interval = Soon };
        readonly DispatcherTimer settle = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(150) };
        readonly DispatcherTimer leave = new DispatcherTimer { Interval = TimeSpan.FromSeconds(10) };
        HwndSource source;
        int unanswered;
        bool on;

        /// `changed` gets the state, null while the tray program is not there,
        /// and why a switch asked for here failed.
        public TypingState(Action<bool?, Failure> changed)
        {
            this.changed = changed;
            retry.Tick += (_, _) =>
            {
                // Only a question left without an answer.
                if (retry.Interval == Soon && ++unanswered >= 2) changed(null, Failure.None);
                Send();
            };
            leave.Tick += (_, _) => { leave.Stop(); source?.RemoveHook(Hook); source = null; };
            // An app still switching reports its old keyboard for a moment.
            settle.Tick += (_, _) => { settle.Stop(); this.changed(on, Failure.None); };
        }

        public void Start(Window window)
        {
            if (leave.IsEnabled)
            {
                leave.Stop();
                Send();
            }
            if (source != null) return;
            source = PresentationSource.FromVisual(window) as HwndSource;
            if (source == null) return;
            source.AddHook(Hook);
            // This window may have been opened by an elevated program; the
            // tray always runs with the user's rights.
            ChangeWindowMessageFilterEx(source.Handle, State, 1 /* MSGFLT_ALLOW */, IntPtr.Zero);
            unanswered = 0;
            Send();
        }

        /// Leaving the page. A switch made just before may still fail, and the
        /// window says so on any page.
        public void Stop()
        {
            retry.Stop();
            settle.Stop();
            if (source != null) leave.Start();
        }

        /// Asks again: the tray program may have been closed or started since.
        public void Refresh()
        {
            if (source != null && !leave.IsEnabled) Send();
        }

        public void Switch(bool to)
        {
            // Not what was told before this.
            settle.Stop();
            if (source == null) return;
            var window = TrayProgram.Window;
            if (window != IntPtr.Zero) PostMessage(window, Set, (IntPtr)(to ? 1 : 0), source.Handle);
            // It answers this too; asked again when it does not.
            Wait();
        }

        // Until it answers: it may be starting along with this window.
        void Send()
        {
            var window = TrayProgram.Window;
            if (window != IntPtr.Zero) PostMessage(window, Ask, source.Handle, IntPtr.Zero);
            Wait();
        }

        void Wait()
        {
            retry.Stop();
            retry.Interval = Soon;
            retry.Start();
        }

        IntPtr Hook(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
        {
            // Not marked handled: the page gone back to listens as well.
            if (msg != State) return IntPtr.Zero;
            // Still now and then: the program may be closed while this shows.
            retry.Interval = Later;
            unanswered = 0;
            on = wParam != IntPtr.Zero;
            settle.Stop();
            // A failure is final: the tray program has waited already.
            if (lParam != IntPtr.Zero) changed(on, (Failure)(int)lParam);
            else settle.Start();
            return IntPtr.Zero;
        }

        [DllImport("user32.dll", EntryPoint = "PostMessageW")]
        static extern bool PostMessage(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll")]
        static extern bool ChangeWindowMessageFilterEx(IntPtr hwnd, int msg, int action, IntPtr change);
    }
}
