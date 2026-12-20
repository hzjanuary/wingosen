using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    public partial class AboutPage : Page, ISettingsPage
    {
        const string Website = "https://ngosen.github.io/";
        // The Ngó Sen page's Messenger, as in the Linux window.
        const string Messenger = "https://m.me/61595753582618";
        // The choice of issue forms.
        const string Issues = "https://github.com/ngosen/wingosen/issues/new/choose";

        bool loading;
        System.Version update;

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
            loading = true;
            var offForMachine = UpdateOffForMachine();
            Check.IsChecked = !offForMachine && Store.Get("UpdateCheck") == "1";
            Check.IsEnabled = !offForMachine;
            CheckHelp.Text = offForMachine ? "Quản trị viên đã tắt việc này cho máy này." : CheckText;
            loading = false;
            ShowUpdate();
        }

        const string CheckText = "Mỗi ngày Ngó Sen hỏi GitHub một lần xem có bản mới không. GitHub chỉ thấy địa chỉ IP, như khi bạn mở trang đó bằng trình duyệt. Không gửi chữ bạn gõ.";

        /// The card for a newer release, while the check is on.
        void ShowUpdate()
        {
            update = Check.IsChecked == true ? UpdateInfo.Newer(LatestRelease(), Machine.Version().Version) : null;
            UpdateCard.Visibility = update == null ? Visibility.Collapsed : Visibility.Visible;
            if (update != null) UpdateTitle.Text = $"Đã có Ngó Sen {update.Major}.{update.Minor}.{update.Build}";
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        static void Open(string url)
        {
            try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }
            catch (System.ComponentModel.Win32Exception) { MainWindow.ShowError($"Không mở được {url}."); }
        }

        /// Whether an administrator turned the update check off for every user.
        static bool UpdateOffForMachine()
        {
            using (var k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\NgoSen"))
                return k?.GetValue("UpdateCheck") is int v && v == 0;
        }

        /// The latest release the tray's last check found.
        static string LatestRelease()
        {
            using (var k = Registry.CurrentUser.OpenSubKey(@"Software\NgoSen"))
                return k?.GetValue("UpdateLatest") as string;
        }

        void OnWebsite(object sender, RoutedEventArgs e) => Open(Website);
        void OnUpdate(object sender, RoutedEventArgs e) { if (update != null) Open(UpdateInfo.Page(update)); }

        void OnCheck(object sender, RoutedEventArgs e)
        {
            if (loading) return;
            Pages.Save(this, "UpdateCheck", Check.IsChecked == true ? "1" : "0", "Báo khi có bản mới");
            ShowUpdate();
        }

        void OnMessenger(object sender, RoutedEventArgs e) => Open(Messenger);
        void OnGitHub(object sender, RoutedEventArgs e) => Open(Issues);
        void OnCopy(object sender, RoutedEventArgs e) => CheckPage.CopyReport();
    }
}
