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
            hide.Tick += (_, _) => HideSavedUnlessInUse();
            // Ctrl+Z undoes the last saved change even after the message is gone:
            // Tab cannot reach its button in time. The test field handles its own
            // Ctrl+Z first, so typing there is undone as usual.
            KeyDown += (_, e) =>
            {
                if (e.Key == System.Windows.Input.Key.Z && System.Windows.Input.Keyboard.Modifiers == System.Windows.Input.ModifierKeys.Control && undo != null)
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
        }

        /// Shows "Đã lưu “label”." with Undo for the change just saved.
        internal static void ShowSaved(string label, Saved saved)
        {
            if (Application.Current.MainWindow is MainWindow w) w.Show(label, saved);
        }

        const string Reopen = " App đang mở cần mở lại mới dùng cài đặt mới.";

        void Show(string label, Saved saved)
        {
            undo = saved;
            UndoButton.Visibility = Visibility.Visible;
            SavedText.Text = $"Đã lưu “{label}”." + (saved.Applied ? "" : Reopen);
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
            var applied = Store.Undo(undo);
            undo = null;
            TypingPage.Current?.Reload();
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
