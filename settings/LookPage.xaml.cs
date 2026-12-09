using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Wpf.Ui.Appearance;

namespace NgoSen.Settings
{
    /// One TrayIcon value with the icons it puts in the taskbar.
    public sealed class TrayChoice
    {
        public string Value { get; set; }
        public string Label { get; set; }
        public ImageSource V { get; set; }
        public ImageSource E { get; set; }
        public override string ToString() => Label;
    }

    public partial class LookPage : Page, ISettingsPage
    {
        bool loading;

        public LookPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            // The letters are drawn in one colour that must show on the page.
            ThemeChangedEvent repaint = (_, _) => Reload();
            Loaded += (_, _) => ApplicationThemeManager.Changed += repaint;
            Unloaded += (_, _) => ApplicationThemeManager.Changed -= repaint;
            Reload();
        }

        static ImageSource Icon(string name) =>
            new BitmapImage(new Uri($"pack://application:,,,/icons/{name}-40.png"));

        static bool DarkPage()
        {
            var theme = ApplicationThemeManager.GetAppTheme();
            if (theme != ApplicationTheme.HighContrast) return theme == ApplicationTheme.Dark;
            var c = SystemColors.WindowColor;
            return 0.2126 * c.R + 0.7152 * c.G + 0.0722 * c.B < 128;
        }

        public void Reload()
        {
            loading = true;
            var letters = DarkPage() ? "white" : "black";
            Tray.ItemsSource = new[]
            {
                new TrayChoice { Value = "colour", Label = "Biểu tượng màu", V = Icon("v"), E = Icon("e") },
                new TrayChoice { Value = "letters", Label = "Chữ một màu", V = Icon($"v-{letters}"), E = Icon($"e-{letters}") },
            };
            var value = Store.Get("TrayIcon");
            Tray.SelectedItem = Tray.Items.Cast<TrayChoice>().First(c => c.Value == value);
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnTray(object sender, SelectionChangedEventArgs e)
        {
            if (!loading && Tray.SelectedItem is TrayChoice choice)
                Pages.Save(this, "TrayIcon", choice.Value, "Biểu tượng trên thanh tác vụ");
        }
    }
}
