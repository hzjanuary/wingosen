using System;
using System.Collections.Generic;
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
        // What the last restore replaced, when it is the last change.
        List<BackupChange> restored;

        bool HasUndo => undo != null || restored != null;

        public MainWindow(Type first)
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
                if (e.Key == System.Windows.Input.Key.Z && System.Windows.Input.Keyboard.Modifiers == System.Windows.Input.ModifierKeys.Control && HasUndo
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
                Nav.Navigate(first);
            };
            ApplicationThemeManager.Changed += (_, _) => PaintSavedBar();
            // The tray menu may have changed a setting: it says so when it
            // saves, and activation covers a save from before this window.
            Activated += (_, _) => ShowStored();
            OnEvent(Store.ChangedEvent, ShowStored);
            OnEvent(Store.CheckEvent, () => Nav.Navigate(typeof(CheckPage)));
        }

        void OnEvent(string name, Action act)
        {
            try
            {
                var signal = new System.Threading.EventWaitHandle(false, System.Threading.EventResetMode.AutoReset, name);
                var wait = System.Threading.ThreadPool.RegisterWaitForSingleObject(signal,
                    (_, _) => Dispatcher.BeginInvoke(act), null, -1, false);
                Closed += (_, _) => { wait.Unregister(null); signal.Dispose(); };
            }
            // Without it the window still shows new values when activated.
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

        /// Opens a page of its own from a page of the pane, whose item stays lit.
        internal static void Open(Type page) => (Application.Current.MainWindow as MainWindow)?.Nav.NavigateWithHierarchy(page);

        static bool cameBack;

        internal static void GoBack(Type page)
        {
            if (Application.Current.MainWindow is not MainWindow w) return;
            cameBack = true;
            // By the history, so the mouse's Back button does not open the page left again.
            if (!w.Nav.GoBack()) w.Nav.Navigate(page);
        }

        /// Once after GoBack: the page puts the focus on the button that led away.
        internal static bool CameBack()
        {
            var was = cameBack;
            cameBack = false;
            return was;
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
            w.UndoButton.Visibility = w.HasUndo ? Visibility.Visible : Visibility.Collapsed;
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

        /// Shows what a restore did. It stays until closed: Undo is the only
        /// way back from replacing whole lists.
        internal static void ShowRestored(string text, List<BackupChange> changes)
        {
            if (Application.Current.MainWindow is not MainWindow w) return;
            w.undo = null;
            w.restored = changes;
            w.UndoButton.Visibility = Visibility.Visible;
            w.SavedText.Text = text;
            w.Announce(stays: true);
        }

        /// Whether Undo still goes back to before this restore: the user may
        /// have undone it or saved something else since.
        internal static bool IsRestored(List<BackupChange> changes) =>
            Application.Current.MainWindow is MainWindow w && w.restored == changes;

        void OnCloseMessage(object sender, RoutedEventArgs e) => SavedBar.Visibility = Visibility.Collapsed;

        internal const string Reopen = " App đang mở cần mở lại mới dùng cài đặt mới.";

        void Show(string text, Saved saved)
        {
            undo = saved;
            restored = null;
            UndoButton.Visibility = Visibility.Visible;
            SavedText.Text = text + (saved.Applied ? "" : Reopen);
            Announce();
        }

        void Announce(bool stays = false)
        {
            CloseButton.Visibility = stays ? Visibility.Visible : Visibility.Collapsed;
            SavedBar.Visibility = Visibility.Visible;
            // A live setting alone announces nothing; the event makes it speak.
            System.Windows.Automation.Peers.UIElementAutomationPeer.CreatePeerForElement(SavedText)
                ?.RaiseAutomationEvent(System.Windows.Automation.Peers.AutomationEvents.LiveRegionChanged);
            hide.Stop();
            if (!stays) hide.Start();
        }

        // Stays while the pointer or the keyboard is on it.
        void HideSavedUnlessInUse()
        {
            if (SavedBar.IsMouseOver || SavedBar.IsKeyboardFocusWithin) return;
            hide.Stop();
            SavedBar.Visibility = Visibility.Collapsed;
        }

        void UndoRestore()
        {
            int left;
            try { left = Store.Undo(restored); }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                Tsf.NotifySettingsChanged();
                Pages.Current?.Reload();
                // Undo can go on with the rest.
                SavedText.Text = "Chưa hoàn tác hết: cài đặt đang bận hoặc Windows không cho ghi. Bấm Hoàn tác lần nữa.";
                UndoButton.Visibility = Visibility.Visible;
                Announce(stays: true);
                return;
            }
            restored = null;
            var applied = Tsf.NotifySettingsChanged();
            Pages.Current?.Reload();
            UndoButton.Visibility = Visibility.Collapsed;
            SavedText.Text = "Đã hoàn tác khôi phục." + (left > 0 ? $" Giữ {left} mục bạn đã đổi sau đó." : "") + (applied ? "" : Reopen);
            Announce();
        }

        void OnUndo(object sender, RoutedEventArgs e)
        {
            if (restored != null)
            {
                UndoRestore();
                return;
            }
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
