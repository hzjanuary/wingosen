using System;
using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace NgoSen.Settings
{
    public partial class MainWindow : FluentWindow
    {
        readonly DispatcherTimer hide = new DispatcherTimer { Interval = TimeSpan.FromSeconds(5) };
        Saved undo;

        public MainWindow()
        {
            InitializeComponent();
            // At large scaling a small screen's work area is below the minimum.
            MinWidth = Math.Min(MinWidth, SystemParameters.WorkArea.Width);
            MinHeight = Math.Min(MinHeight, SystemParameters.WorkArea.Height);
            Width = Math.Min(Width, SystemParameters.WorkArea.Width);
            Height = Math.Min(Height, SystemParameters.WorkArea.Height);
            SizeChanged += (_, _) => FitWidth();
            hide.Tick += (_, _) => HideSavedUnlessInUse();
            // Ctrl+Z undoes the last saved change even after the message is gone:
            // Tab cannot reach its button in time. A text field with typing to
            // undo keeps its own Ctrl+Z; an empty one would swallow the key.
            PreviewKeyDown += (_, e) =>
            {
                if (e.Key == System.Windows.Input.Key.Z && System.Windows.Input.Keyboard.Modifiers == System.Windows.Input.ModifierKeys.Control && undo != null
                    && !(System.Windows.Input.Keyboard.FocusedElement is System.Windows.Controls.Primitives.TextBoxBase { CanUndo: true }))
                {
                    OnUndo(this, null);
                    e.Handled = true;
                }
            };
            Loaded += (_, _) =>
            {
                SystemThemeWatcher.Watch(this, WindowBackdropType.Mica, updateAccents: false);
                PaintSavedBar();
                Nav.Navigate(typeof(TypingPage));
            };
            ApplicationThemeManager.Changed += (_, _) => PaintSavedBar();
            // The tray menu may have changed a setting: it says so when it
            // saves, and activation covers a save from before this window.
            Activated += (_, _) => ShowStored();
            try
            {
                var changed = new System.Threading.EventWaitHandle(false, System.Threading.EventResetMode.AutoReset, Store.ChangedEvent);
                var wait = System.Threading.ThreadPool.RegisterWaitForSingleObject(changed,
                    (_, _) => Dispatcher.BeginInvoke(new Action(ShowStored)), null, -1, false);
                Closed += (_, _) => { wait.Unregister(null); changed.Dispose(); };
            }
            // Without it the window still catches up when activated.
            catch (Exception) { }
        }

        /// Shows the stored values, and drops an Undo that would put a value
        /// back over a newer one.
        void ShowStored()
        {
            Pages.Current?.Reload();
            if (undo != null && !Store.StillSaved(undo))
            {
                undo = null;
                hide.Stop();
                SavedBar.Visibility = Visibility.Collapsed;
            }
        }

        // Below this width the pane folds to its icons and the page margins
        // narrow, so each card keeps its control in view.
        internal const double Narrow = 900;

        void FitWidth()
        {
            bool narrow = ActualWidth < Narrow;
            if (Nav.IsPaneOpen == narrow) Nav.IsPaneOpen = !narrow;
            Wordmark.Visibility = narrow ? Visibility.Hidden : Visibility.Visible;
            SavedBar.Margin = new Thickness(narrow ? 72 : 320, 0, narrow ? 16 : 40, 24);
            Pages.Current?.SetNarrow(narrow);
        }

        /// A message with nothing of its own to undo (a file written).
        /// Undo still takes back the last change with Ctrl+Z; the button
        /// would read as undoing this.
        internal static void ShowNote(string text)
        {
            if (Application.Current.MainWindow is not MainWindow w) return;
            w.UndoButton.Visibility = Visibility.Collapsed;
            w.SavedText.Text = text;
            w.Announce();
        }

        internal static void ShowError(string text)
        {
            if (Application.Current.MainWindow is not MainWindow w) return;
            w.UndoButton.Visibility = w.undo != null ? Visibility.Visible : Visibility.Collapsed;
            w.SavedText.Text = text;
            w.Announce();
        }

        /// Shows "Đã lưu “label”." with Undo for the change just saved.
        internal static void ShowSaved(string label, Saved saved) => ShowDone($"Đã lưu “{label}”.", saved);

        /// Shows what a change did ("Đã xoá gõ tắt “vn”.") with Undo.
        internal static void ShowDone(string text, Saved saved)
        {
            if (Application.Current.MainWindow is MainWindow w) w.Show(text, saved);
        }

        internal const string Reopen = " App đang mở cần mở lại mới dùng cài đặt mới.";

        void Show(string text, Saved saved)
        {
            undo = saved;
            UndoButton.Visibility = Visibility.Visible;
            SavedText.Text = text + (saved.Applied ? "" : Reopen);
            Announce();
        }

        void Announce()
        {
            SavedBar.Visibility = Visibility.Visible;
            // A live setting alone announces nothing; the event makes it speak.
            System.Windows.Automation.Peers.UIElementAutomationPeer.CreatePeerForElement(SavedText)
                ?.RaiseAutomationEvent(System.Windows.Automation.Peers.AutomationEvents.LiveRegionChanged);
            hide.Stop();
            hide.Start();
        }

        // Stays while the pointer or the keyboard is on it.
        void HideSavedUnlessInUse()
        {
            if (SavedBar.IsMouseOver || SavedBar.IsKeyboardFocusWithin) return;
            hide.Stop();
            SavedBar.Visibility = Visibility.Collapsed;
        }

        void OnUndo(object sender, RoutedEventArgs e)
        {
            if (undo == null) return;
            ShowStored();
            if (undo == null) return;
            bool applied;
            try { applied = Store.Undo(undo); }
            catch (Exception ex) when (Store.IsWriteError(ex))
            {
                ShowError("Không hoàn tác được: Windows không cho ghi cài đặt.");
                return;
            }
            undo = null;
            Pages.Current?.Reload();
            if (applied)
            {
                hide.Stop();
                SavedBar.Visibility = Visibility.Collapsed;
                return;
            }
            UndoButton.Visibility = Visibility.Collapsed;
            SavedText.Text = "Đã hoàn tác." + Reopen;
            Announce();
        }

        /// The saved message's colours: a light enamel fill with an enamel
        /// border, darker in a dark theme (the Linux window's `saved-*`).
        void PaintSavedBar()
        {
            var theme = ApplicationThemeManager.GetAppTheme();
            if (theme == ApplicationTheme.HighContrast)
            {
                SavedBar.SetResourceReference(System.Windows.Controls.Border.BackgroundProperty, SystemColors.WindowBrushKey);
                SavedBar.SetResourceReference(System.Windows.Controls.Border.BorderBrushProperty, SystemColors.WindowTextBrushKey);
                SavedIcon.SetResourceReference(ForegroundProperty, SystemColors.WindowTextBrushKey);
                return;
            }
            var dark = theme == ApplicationTheme.Dark;
            SavedBar.Background = Brush(dark ? 0x183a33 : 0xe1efe9);
            SavedBar.BorderBrush = Brush(dark ? 0x3f9c8b : 0x1c6b5f);
            SavedIcon.Foreground = Brush(dark ? 0x7fc8b8 : 0x1c6b5f);
        }

        static SolidColorBrush Brush(int rgb) =>
            new SolidColorBrush(Color.FromRgb((byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb));
    }
}
