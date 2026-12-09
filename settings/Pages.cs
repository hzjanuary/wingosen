using System;
using System.Windows;
using System.Windows.Controls;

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

        /// Saves a change and shows "Đã lưu" with Undo, or the error.
        public static void Save(ISettingsPage page, string name, string value, string label)
        {
            if (Store.Get(name) == value) return;
            Saved saved;
            try { saved = Store.Set(name, value); }
            catch (Exception e) when (Store.IsWriteError(e))
            {
                page.Reload();
                MainWindow.ShowError($"Không lưu được “{label}”: Windows không cho ghi cài đặt.");
                return;
            }
            MainWindow.ShowSaved(label, saved);
        }
    }
}
