using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class TypingPage : Page, ISettingsPage
    {
        // What each input method's keys look like for "việt".
        static readonly Dictionary<string, string> examples = new Dictionary<string, string>
        {
            ["Telex"] = "vieetj → việt",
            ["VNI"] = "vie6t5 → việt",
            ["Telex + VNI"] = "vieetj, vie6t5 → việt",
            ["Telex + VNI + VIQR"] = "vieetj, vie6t5, vie^.t → việt",
            ["VIQR"] = "vie^.t → việt",
            ["Microsoft layout"] = "vi3t9 → việt",
        };

        const string VietnameseLine = "Đổi như khi bấm biểu tượng V / E cạnh đồng hồ.";

        bool loading;
        readonly TypingState typing;

        public TypingPage()
        {
            InitializeComponent();
            Method.ItemsSource = Store.Spec("InputMethod").Values;
            VietnameseHelp.Text = VietnameseLine;
            typing = new TypingState(ShowVietnamese);
            Pages.Attach(this);
            // Windows 10 lists the keyboard under Vietnamese as its own entry
            // beside Ngo Sen (Windows 11 hides it).
            Win10Note.Visibility = System.Environment.OSVersion.Version.Build < 22000 ? Visibility.Visible : Visibility.Collapsed;
            Loaded += (_, _) =>
            {
                typing.Start(Window.GetWindow(this));
                if (MainWindow.CameBack()) ShowLearned.Focus();
            };
            Unloaded += (_, _) => typing.Stop();
            Reload();
        }

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            Method.SelectedItem = Store.Get("InputMethod");
            Example.Text = examples.TryGetValue(Store.Get("InputMethod"), out var ex) ? ex : "";
            Fix.IsChecked = Store.Get("FixTypos") == "1";
            Learn.IsChecked = Store.Get("LearnDiacritics") != "0";
            ShowLearn();
            loading = false;
            typing.Refresh();
        }

        /// The state the tray icon shows; null while its program is not there.
        void ShowVietnamese(bool? on, TypingState.Failure failed)
        {
            loading = true;
            Vietnamese.IsEnabled = on != null;
            if (on != null) Vietnamese.IsChecked = on;
            VietnameseHelp.Text = on != null ? VietnameseLine
                : "Chương trình nền của Ngó Sen chưa chạy nên chưa đổi được ở đây. Đóng cửa sổ này rồi mở lại Ngó Sen từ menu Start.";
            loading = false;
            // Not an error of a saved setting: without its Undo.
            if (failed == TypingState.Failure.NotFollowed)
                MainWindow.ShowNote("Chưa chuyển được bàn phím. Hãy bấm lại công tắc.");
            else if (failed == TypingState.Failure.Refused)
                MainWindow.ShowNote(on == true
                    ? "Chưa tắt được: không chuyển được sang tiếng Anh. Nếu chưa có tiếng Anh, thêm trong Cài đặt Windows, mục Thời gian & ngôn ngữ."
                    : "Không bật được: Windows không cho chuyển sang Ngó Sen. Xem trang Kiểm tra máy.");
        }

        void OnVietnamese(object sender, RoutedEventArgs e)
        {
            if (!loading) typing.Switch(Vietnamese.IsChecked == true);
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void Save(string name, string value, string label)
        {
            if (!loading) Pages.Save(this, name, value, label);
        }

        void OnMethod(object sender, SelectionChangedEventArgs e)
        {
            if (Method.SelectedItem is string name)
            {
                Example.Text = examples.TryGetValue(name, out var ex) ? ex : "";
                Save("InputMethod", name, "Kiểu gõ");
            }
        }

        // Nothing learns while nothing guesses. What was learned can be seen
        // and forgotten all the same.
        void ShowLearn()
        {
            var guessing = Fix.IsChecked == true || Store.Get("GuessDiacritics") == "1";
            Learn.IsEnabled = guessing;
            LearnHelp.Text = guessing
                ? "Để đoán và sửa đúng hơn, Ngó Sen lưu những chữ có dấu bạn gõ, ngay trên máy này. Không gửi đi đâu."
                : "Chỉ học khi bật Sửa chữ gõ sai ở trên, hoặc Đoán dấu ở trang Nâng cao.";
        }

        void OnFix(object sender, RoutedEventArgs e)
        {
            if (loading) return;
            ShowLearn();
            Save("FixTypos", Fix.IsChecked == true ? "1" : "0", "Sửa chữ gõ sai");
        }

        void OnLearn(object sender, RoutedEventArgs e) =>
            Save("LearnDiacritics", Learn.IsChecked == true ? "1" : "0", "Học từ chữ bạn gõ");

        void OnShowLearned(object sender, RoutedEventArgs e) => MainWindow.Open(typeof(LearnedPage));
    }
}
