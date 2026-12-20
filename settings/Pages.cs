using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

namespace NgoSen.Settings
{
    /// A page of settings: shows the saved values again after Undo, and
    /// narrows its margins with the window.
    interface ISettingsPage
    {
        void Reload();
        void SetNarrow(bool narrow);
    }

    static class Pages
    {
        /// The page on screen, for Undo to show the value it put back.
        public static ISettingsPage Current { get; private set; }

        /// Tracks the page while it is on screen. Values are read again each
        /// time it shows: a page kept by the navigation may be out of date.
        public static void Attach<T>(T page) where T : Page, ISettingsPage
        {
            page.Loaded += (_, _) =>
            {
                Current = page;
                page.SetNarrow(Window.GetWindow(page)?.ActualWidth < MainWindow.Narrow);
                page.Reload();
            };
            page.Unloaded += (_, _) => { if (Current == page) Current = null; };
        }

        public static void Fit(FrameworkElement body, bool narrow) =>
            body.Margin = narrow ? new Thickness(16, 8, 16, 104) : new Thickness(32, 8, 40, 104);

        /// At the top or bottom of a list inside a page, or with nothing to
        /// scroll, the wheel scrolls the page instead.
        public static void PassWheel(ItemsControl list, MouseWheelEventArgs e)
        {
            if (VisualTreeHelper.GetChildrenCount(list) == 0 || !(VisualTreeHelper.GetChild(list, 0) is ScrollViewer inner)) return;
            bool up = e.Delta > 0;
            if (up ? inner.VerticalOffset > 0 : inner.VerticalOffset < inner.ScrollableHeight) return;
            e.Handled = true;
            var forward = new MouseWheelEventArgs(e.MouseDevice, e.Timestamp, e.Delta) { RoutedEvent = UIElement.MouseWheelEvent };
            ((UIElement)list.Parent).RaiseEvent(forward);
        }

        /// Saves a change and shows "Đã lưu" with Undo, or the error.
        public static void Save(ISettingsPage page, string name, string value, string label) =>
            Save(page, label, (name, value));

        /// Saves several settings as one change, which Undo puts back together.
        public static void Save(ISettingsPage page, string label, params (string Name, string Value)[] changes)
        {
            Saved last = null;
            try
            {
                foreach (var (name, value) in changes)
                {
                    if (Store.Get(name) == value) continue;
                    var saved = Store.Set(name, value);
                    // Set may have chained a change of its own.
                    var tail = saved;
                    while (tail.Also != null) tail = tail.Also;
                    tail.Also = last;
                    last = saved;
                }
            }
            catch (Exception e) when (Store.IsWriteError(e))
            {
                // Puts back what this change already wrote.
                try { if (last != null) Store.Undo(last); }
                catch (Exception u) when (Store.IsWriteError(u)) { }
                page.Reload();
                MainWindow.ShowError($"Không lưu được “{label}”: Windows không cho ghi cài đặt.");
                return;
            }
            if (last != null) MainWindow.ShowSaved(label, last);
        }
    }
}
