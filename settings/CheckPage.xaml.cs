using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using Wpf.Ui.Controls;

namespace NgoSen.Settings
{
    /// One check as a row: icon, words and what a screen reader says.
    public sealed class CheckRow
    {
        public string Title { get; set; }
        public string Detail { get; set; }
        public bool Ok { get; set; }
        public SymbolRegular Symbol => Ok ? SymbolRegular.CheckmarkCircle24 : SymbolRegular.ErrorCircle24;
        public string Spoken => $"{Title}: {Detail}";
    }

    public partial class CheckPage : Page, ISettingsPage
    {
        bool loading;

        public CheckPage()
        {
            InitializeComponent();
            Pages.Attach(this);
        }

        public void Reload()
        {
            loading = true;
            var level = Store.Get("Log");
            Log.IsChecked = level != "0";
            // Log=1, set by hand, logs events only.
            LogHelp.Text = level == "1"
                ? "Đang ghi sự kiện, chưa ghi từng phím. Tắt rồi bật lại để ghi cả từng phím."
                : "Ghi liên tục vào tệp việc bộ gõ làm ở từng phím, cho lỗi cần theo dõi lâu; thường chỉ cần Lưu nhật ký gõ ở trên. Không ghi chữ đã gõ. Bật lên là bắt đầu nhật ký mới; gửi xong thì tắt.";
            loading = false;
            ShowChecks();
            ShowFolder();
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void ShowChecks()
        {
            var checks = Machine.Checks();
            Rows.ItemsSource = checks.Select(c => new CheckRow
            {
                Title = c.Title,
                Detail = c.Detail,
                Ok = c.Ok,
            }).ToList();
            var failed = checks.Count(c => !c.Ok);
            Summary.Text = failed == 0 ? "Mọi thứ đã sẵn sàng" : $"Có {failed} việc cần sửa";
            var byInstaller = checks.Count(c => !c.Ok && c.InstallerFixes);
            SummaryHelp.Text = failed == 0
                ? "Bộ cài đã làm đủ các việc dưới đây."
                : byInstaller == failed
                    ? "Chạy lại bộ cài Ngó Sen (install.cmd) để sửa, rồi bấm Kiểm tra lại."
                    : byInstaller == 0
                        ? "Làm theo hướng dẫn ở dòng bị lỗi, rồi bấm Kiểm tra lại."
                        : "Làm theo hướng dẫn ở dòng có hướng dẫn riêng, chạy lại bộ cài Ngó Sen (install.cmd) cho các dòng còn lại, rồi bấm Kiểm tra lại.";
        }

        void ShowFolder()
        {
            var file = new FileInfo(Machine.LogFile);
            var own = Machine.PrivateLogs();
            OpenFolder.IsEnabled = Directory.Exists(Machine.LogFolder);
            FolderHelp.Text = !file.Exists && own.Count == 0
                ? "Chưa có nhật ký liên tục. Nhật ký gõ đã lưu cũng nằm trong thư mục này."
                : $@"%LOCALAPPDATA%\NgoSen · {Size(file.Exists ? file.Length : 0)}"
                  + (own.Count == 0 ? "" : $" · {own.Count} app từ Store ghi riêng trong thư mục của app đó");
        }

        static string Size(long bytes) =>
            bytes < 1024 * 1024 ? $"{Math.Max(1, bytes / 1024)} KB" : $"{bytes / (1024.0 * 1024):0.#} MB";

        void OnRecheck(object sender, RoutedEventArgs e)
        {
            ShowChecks();
            ShowFolder();
            // Focus stays on the button: the event makes the new summary speak.
            System.Windows.Automation.Peers.UIElementAutomationPeer.CreatePeerForElement(Summary)
                ?.RaiseAutomationEvent(System.Windows.Automation.Peers.AutomationEvents.LiveRegionChanged);
        }

        void OnLog(object sender, RoutedEventArgs e)
        {
            if (loading) return;
            var on = Log.IsChecked == true;
            // Only when the switch really turns logging on: a page left open
            // after logging started elsewhere keeps that log.
            if (on && Store.Get("Log") == "0") Machine.FreshLog();
            Pages.Save(this, "Log", on ? "2" : "0", "Ghi nhật ký");
            Reload();
        }

        /// The background program gathers every app's log and shows the
        /// file; with none running, the copy started here does it and exits.
        void OnSaveLog(object sender, RoutedEventArgs e)
        {
            var tray = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ngosen-tray.exe");
            try { Process.Start(tray, "--save-log"); }
            catch (System.ComponentModel.Win32Exception) { MainWindow.ShowError("Không lưu được nhật ký gõ: không chạy được chương trình nền của Ngó Sen. Hãy cài lại Ngó Sen."); }
        }

        void OnOpenFolder(object sender, RoutedEventArgs e)
        {
            try { Process.Start("explorer.exe", $"\"{Machine.LogFolder}\""); }
            catch (System.ComponentModel.Win32Exception) { MainWindow.ShowError("Không mở được thư mục nhật ký."); }
        }

        void OnCopy(object sender, RoutedEventArgs e) => CopyReport();

        /// Puts the machine report on the clipboard and says so; shared with
        /// the about page.
        internal static void CopyReport()
        {
            try
            {
                Clipboard.SetText(Machine.Report());
                MainWindow.ShowNote("Đã chép thông tin máy. Dán vào tin nhắn gửi Ngó Sen.");
            }
            catch (COMException)
            {
                // Another app holds the clipboard open.
                MainWindow.ShowError("Không chép được: một app khác đang giữ bộ nhớ tạm. Bấm lại sau giây lát.");
            }
        }
    }
}
