using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class AboutPage : Page, ISettingsPage
    {
        const string Website = "https://ngosen.github.io/";
        // The Ngó Sen page's Messenger, as in the Linux window.
        const string Messenger = "https://m.me/61595753582618";

        public AboutPage()
        {
            InitializeComponent();
            Pages.Attach(this);
        }

        public void Reload()
        {
            var (version, stamp) = Machine.Version();
            var day = Machine.BuildDay(stamp);
            VersionText.Text = day == null ? $"Phiên bản {version}" : $"Phiên bản {version} · bản dựng {day}";
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        static void Open(string url)
        {
            try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }
            catch (System.ComponentModel.Win32Exception) { MainWindow.ShowError($"Không mở được {url}."); }
        }

        void OnWebsite(object sender, RoutedEventArgs e) => Open(Website);
        void OnMessenger(object sender, RoutedEventArgs e) => Open(Messenger);
        void OnCopy(object sender, RoutedEventArgs e) => CheckPage.CopyReport();
    }
}
