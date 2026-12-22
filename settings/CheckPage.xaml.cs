using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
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
        public List<string> Removable { get; set; }
        public bool Addable { get; set; }
        public bool CanFix { get; set; }
        public string FixText => Addable ? CanFix ? "Thêm lại" : "Đang thêm…" : CanFix ? "Gỡ giúp tôi" : "Đang gỡ…";
        public Visibility FixShown => Addable || Removable.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    public partial class CheckPage : Page, ISettingsPage
    {
        bool loading;
        // Static: the page can be left and opened again meanwhile.
        static bool fixing;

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
                Removable = c.Removable,
                Addable = c.Addable,
                CanFix = !fixing,
            }).ToList();
            (Summary.Text, SummaryHelp.Text) = Check.Summary(checks);
        }

        void ShowFolder()
        {
            var file = new FileInfo(Machine.LogFile);
            var own = Machine.PrivateLogApps();
            OpenFolder.IsEnabled = Directory.Exists(Machine.LogFolder);
            FolderHelp.Text = !file.Exists && own == 0
                ? "Chưa có nhật ký liên tục. Nhật ký gõ đã lưu cũng nằm trong thư mục này."
                : $@"%LOCALAPPDATA%\NgoSen · {Size(file.Exists ? file.Length : 0)}"
                  + (own == 0 ? "" : $" · {own} app từ Store ghi riêng trong thư mục của app đó");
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

        async void OnFix(object sender, RoutedEventArgs e)
        {
            if (fixing) return;
            if ((sender as FrameworkElement)?.DataContext is CheckRow { Addable: true }) await Add();
            else await Remove();
        }

        async Task Add()
        {
            fixing = true;
            ShowChecks();
            // The pressed button went with its row.
            Recheck.Focus();
            var done = false;
            try
            {
                var run = Task.Run(KeyboardAdding.Run);
                if (await Task.WhenAny(run, Task.Delay(TimeSpan.FromSeconds(30))) != run)
                    MainWindow.ShowNote("Windows thêm lâu hơn thường lệ, hãy đợi thêm.");
                done = await run;
            }
            finally { fixing = false; }
            (Pages.Current as CheckPage)?.ShowChecks();
            if (done) MainWindow.ShowNote("Đã thêm lại Ngó Sen vào danh sách bàn phím.");
            else MainWindow.ShowError("Không thêm được. Chạy lại bộ cài Ngó Sen để thêm.");
        }

        async Task Remove()
        {
            // Looked at again: the page may have been open for a while.
            var tips = Machine.Checks().SelectMany(c => c.Removable).ToList();
            fixing = tips.Count > 0;
            ShowChecks();
            // The pressed button went with its row.
            Recheck.Focus();
            if (!fixing) return;
            var done = false;
            try
            {
                var run = Task.Run(() => KeyboardRemoval.Run(tips));
                if (await Task.WhenAny(run, Task.Delay(TimeSpan.FromSeconds(30))) != run)
                    MainWindow.ShowNote("Windows gỡ lâu hơn thường lệ, hãy đợi thêm.");
                done = await run;
            }
            finally { fixing = false; }
            (Pages.Current as CheckPage)?.ShowChecks();
            if (done)
                MainWindow.ShowNote("Đã gỡ bàn phím thừa."
                    + (ExtraKeyboards.ComesBack(tips) ? " Nếu gỡ cài đặt Ngó Sen, Windows sẽ có lại bàn phím này." : ""));
            else
                MainWindow.ShowError("Không gỡ được. Gỡ trong Cài đặt của Windows, phần Ngôn ngữ (Time & language).");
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
