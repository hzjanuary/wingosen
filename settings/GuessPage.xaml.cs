using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class GuessPage : Page, ISettingsPage
    {
        bool loading;

        public GuessPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Reload();
        }

        bool chat;

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            // As the input method reads them: only 1 turns marks on, only 0
            // turns fixing off.
            Marks.IsChecked = Store.Get("GuessDiacritics") == "1";
            Fix.IsChecked = Store.Get("FixTypos") != "0";
            var level = Store.Get("GuessFixStrength");
            Level.SelectedItem = Level.Items.Cast<ComboBoxItem>().FirstOrDefault(i => (string)i.Tag == level)
                ?? Level.Items[0];
            Learn.IsChecked = Store.Get("LearnDiacritics") != "0";
            chat = Store.Get("ChatShorthand") == "1";
            var keep = Store.Get("KeepAfter");
            Keep.SelectedItem = Keep.Items.Cast<ComboBoxItem>().FirstOrDefault(i => (string)i.Tag == keep)
                ?? Keep.Items[1];
            ShowLevel();
            ShowLearn();
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        // The level only matters while fixing is on. The card does not dim
        // its own text, so the label and help line go grey with the box.
        void ShowLevel()
        {
            var on = Fix.IsChecked == true;
            LevelCard.IsEnabled = on;
            LevelLabel.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorPrimaryBrush" : "TextFillColorDisabledBrush");
            LevelHelp.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorSecondaryBrush" : "TextFillColorDisabledBrush");
        }

        // Nothing learns while nothing guesses, except the chat abbreviations
        // taken back (Gõ tắt page), which the same switch stops. The count
        // only matters while Đoán chữ learns.
        void ShowLearn()
        {
            var guessing = Marks.IsChecked == true || Fix.IsChecked == true;
            Dim(LearnCard, LearnLabel, LearnHelp, guessing || chat);
            Dim(KeepCard, KeepLabel, KeepHelp, guessing && Learn.IsChecked == true);
        }

        static void Dim(FrameworkElement card, TextBlock label, TextBlock help, bool on)
        {
            card.IsEnabled = on;
            label.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorPrimaryBrush" : "TextFillColorDisabledBrush");
            help.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorSecondaryBrush" : "TextFillColorDisabledBrush");
        }

        void OnSwitch(object sender, RoutedEventArgs e)
        {
            if (sender == Fix) ShowLevel();
            ShowLearn();
            if (loading) return;
            if (sender == Marks) Pages.Save(this, "GuessDiacritics", Marks.IsChecked == true ? "1" : "0", "Thêm dấu cho chữ gõ không dấu");
            else Pages.Save(this, "FixTypos", Fix.IsChecked == true ? "1" : "0", "Sửa chữ gõ sai");
        }

        void OnLearn(object sender, RoutedEventArgs e)
        {
            ShowLearn();
            if (!loading) Pages.Save(this, "LearnDiacritics", Learn.IsChecked == true ? "1" : "0", "Học từ chữ bạn gõ");
        }

        void OnKeep(object sender, SelectionChangedEventArgs e)
        {
            if (!loading && Keep.SelectedItem is ComboBoxItem item)
                Pages.Save(this, "KeepAfter", (string)item.Tag, "Giữ chữ như đã gõ khi trả về");
        }

        async void OnForget(object sender, RoutedEventArgs e)
        {
            var ask = new Wpf.Ui.Controls.MessageBox
            {
                Owner = Window.GetWindow(this),
                Title = "Quên những gì Đoán dấu đã học?",
                Content = new TextBlock
                {
                    Text = "Đoán dấu sẽ chỉ đoán theo bảng, như trên máy mới cài. Chữ viết tắt khi chat đang để nguyên cũng bung lại. Việc này không hoàn tác được.",
                    TextWrapping = TextWrapping.Wrap,
                },
                PrimaryButtonText = "Quên hết",
                PrimaryButtonAppearance = Wpf.Ui.Controls.ControlAppearance.Danger,
                IsSecondaryButtonEnabled = false,
                CloseButtonText = "Huỷ",
            };
            if (await ask.ShowDialogAsync() != Wpf.Ui.Controls.MessageBoxResult.Primary) return;
            Forget.IsEnabled = false;
            // Waits for the files' lock, which an app saving holds.
            var result = await Task.Run(Learned.ForgetAll);
            Forget.IsEnabled = true;
            // Apps already open read the files again now, not at their next
            // focus change.
            if (result == Learned.Result.Done) Tsf.NotifySettingsChanged();
            if (result == Learned.Result.Done) MainWindow.ShowNote("Đã quên hết những gì Đoán dấu đã học.");
            else if (result == Learned.Result.NotInstalled) MainWindow.ShowError("Không quên được: chưa thấy Ngó Sen được cài trên máy này.");
            else MainWindow.ShowError("Không quên hết được. Thử lại sau, hoặc gửi “Chép thông tin máy” ở trang Kiểm tra máy.");
        }

        void OnLevel(object sender, SelectionChangedEventArgs e)
        {
            if (!loading && Level.SelectedItem is ComboBoxItem item)
                Pages.Save(this, "GuessFixStrength", (string)item.Tag, "Sửa mạnh tay đến đâu");
        }
    }
}
