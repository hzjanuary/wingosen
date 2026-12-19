using System;
using System.Globalization;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;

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


        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            // As the input method reads them: only 1 turns marks on, only 0
            // turns fixing off.
            Marks.IsChecked = Store.Get("GuessDiacritics") == "1";
            Fix.IsChecked = Store.Get("FixTypos") != "0";
            Learn.IsChecked = Store.Get("LearnDiacritics") != "0";
            var keep = Store.Get("KeepAfter");
            Keep.SelectedItem = Keep.Items.Cast<ComboBoxItem>().FirstOrDefault(i => (string)i.Tag == keep)
                ?? Keep.Items[1];
            ShowLearn();
            loading = false;
            _ = ReadWords();
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        // Nothing learns while nothing guesses. The count only matters while
        // Đoán chữ learns.
        void ShowLearn()
        {
            var guessing = Marks.IsChecked == true || Fix.IsChecked == true;
            Dim(LearnCard, LearnLabel, LearnHelp, guessing);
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

        public sealed class WordRow
        {
            public WordRow(string word) { Word = word; }
            public string Word { get; }
            public string ForgetName => $"Quên “{Word}”";
        }

        // In Vietnamese order: by code, đ and accented letters come after z.
        static readonly StringComparer Vietnamese = StringComparer.Create(CultureInfo.GetCultureInfo("vi-VN"), true);

        string[] words = new string[0];
        // The last read asked for: an older one ending later is dropped.
        int reading;

        /// Reads the learned words on another thread, and shows them.
        /// `quiet`: after forgetting a word, whose note says it.
        async Task ReadWords(bool quiet = false)
        {
            var mine = ++reading;
            var (result, found) = await Task.Run(() =>
            {
                var r = Learned.Words(out var list);
                return (r, list);
            });
            if (mine != reading) return;
            words = found.Select(w => w.Key).OrderBy(w => w, Vietnamese).ToArray();
            WordsLine.Text = result switch
            {
                Learned.Result.Done => words.Length == 0 ? "Chưa học chữ mới nào." : $"Đã học {words.Length:N0} chữ mới.",
                Learned.Result.NotInstalled => "Chưa thấy Ngó Sen được cài trên máy này.",
                Learned.Result.OldBuild => "Bộ gõ đang cài là bản cũ nên chưa xem được. Cài bản mới rồi mở lại cửa sổ này.",
                Learned.Result.Elevated => "Chưa xem được khi cửa sổ này chạy bằng quyền quản trị. Đóng lại rồi mở Ngó Sen từ menu Start.",
                _ => "Chưa đọc được những chữ đã học. Mở lại trang này để thử lại.",
            };
            // A live setting alone announces nothing.
            if (!quiet)
                System.Windows.Automation.Peers.UIElementAutomationPeer.CreatePeerForElement(WordsLine)
                    ?.RaiseAutomationEvent(System.Windows.Automation.Peers.AutomationEvents.LiveRegionChanged);
            // The rows are made again. The user may have moved to another word
            // while the files were busy, so this is not always the forgotten one.
            var focused = WordList.IsKeyboardFocusWithin ? (Keyboard.FocusedElement as FrameworkElement)?.DataContext as WordRow : null;
            var at = focused == null ? -1 : WordList.Items.IndexOf(focused);
            ShowWords.IsEnabled = words.Length > 0;
            if (words.Length == 0) OpenWords(false);
            ShowFound();
            if (focused != null) FocusRow(focused.Word, at);
        }

        void OpenWords(bool open)
        {
            WordsPanel.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
            ShowWords.Content = open ? "Ẩn" : "Xem";
            AutomationProperties.SetName(ShowWords, open ? "Ẩn chữ mới đã học" : "Xem chữ mới đã học");
            if (!open) FindWord.Text = "";
        }

        void ShowFound()
        {
            var wanted = FindWord.Text.Trim();
            // As typed, whatever its capitals and however its marks are written.
            try { wanted = wanted.Normalize(); }
            catch (ArgumentException) { }
            var found = words.Where(w => w.IndexOf(wanted, StringComparison.OrdinalIgnoreCase) >= 0);
            WordList.ItemsSource = found.Select(w => new WordRow(w)).ToArray();
            NoneFound.Visibility = WordList.Items.Count == 0 && words.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        }

        void OnShowWords(object sender, RoutedEventArgs e) => OpenWords(WordsPanel.Visibility != Visibility.Visible);

        void OnFindWord(object sender, TextChangedEventArgs e) => ShowFound();

        void OnFindWordKey(object sender, KeyEventArgs e)
        {
            if (e.Key != Key.Escape || FindWord.Text.Length == 0) return;
            FindWord.Text = "";
            e.Handled = true;
        }

        void OnWordsWheel(object sender, MouseWheelEventArgs e) => Pages.PassWheel(WordList, e);

        bool forgetting;

        // No question first: the word is learned again if it is typed on.
        async void OnForgetWord(object sender, RoutedEventArgs e)
        {
            if (forgetting || ((FrameworkElement)sender).DataContext is not WordRow row) return;
            // One at a time. The list is not disabled meanwhile: that would
            // take the focus from the button.
            forgetting = true;
            var result = await Task.Run(() => Learned.ForgetWord(row.Word));
            // After a failure too: the word may have left the files before it.
            if (result == Learned.Result.Done || result == Learned.Result.Failed) Tsf.NotifySettingsChanged();
            await ReadWords(quiet: true);
            forgetting = false;
            if (result == Learned.Result.Done) MainWindow.ShowNote($"Đã quên “{row.Word}”.");
            // Forgotten or faded meanwhile in an app: gone, as was asked.
            else if (result == Learned.Result.NotThere) MainWindow.ShowNote($"“{row.Word}” không còn trong những chữ đã học.");
            else if (result == Learned.Result.Elevated) MainWindow.ShowError("Không quên được khi cửa sổ này chạy bằng quyền quản trị. Đóng lại rồi mở Ngó Sen từ menu Start.");
            else if (result == Learned.Result.OldBuild) MainWindow.ShowError("Bộ gõ đang cài là bản cũ. Cài bản mới rồi thử lại.");
            else MainWindow.ShowError($"Không quên được “{row.Word}”: tệp đang bận hoặc không ghi được. Thử lại sau.");
        }

        // Back to the word's own row. When it is gone: to the row now in its
        // place, or out of the list when it was the last.
        void FocusRow(string word, int at)
        {
            if (WordList.Items.Count == 0)
            {
                if (WordsPanel.Visibility == Visibility.Visible) FindWord.Focus();
                else Forget.Focus();
                return;
            }
            var same = Array.FindIndex((WordRow[])WordList.ItemsSource, r => r.Word == word);
            at = same >= 0 ? same : Math.Min(at, WordList.Items.Count - 1);
            WordList.UpdateLayout();
            var row = WordList.ItemContainerGenerator.ContainerFromIndex(at) as FrameworkElement;
            if (row == null || !row.MoveFocus(new TraversalRequest(FocusNavigationDirection.First))) FindWord.Focus();
        }

        async void OnForget(object sender, RoutedEventArgs e)
        {
            var ask = new Wpf.Ui.Controls.MessageBox
            {
                Owner = Window.GetWindow(this),
                Title = "Quên những gì Đoán dấu đã học?",
                Content = new TextBlock
                {
                    Text = "Đoán dấu sẽ chỉ đoán theo bảng, như trên máy mới cài. “Chữ của tôi” ở trang Gõ chữ vẫn giữ. Việc này không hoàn tác được.",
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
            _ = ReadWords();
            if (result == Learned.Result.Done) MainWindow.ShowNote("Đã quên hết những gì Đoán dấu đã học.");
            else if (result == Learned.Result.NotInstalled) MainWindow.ShowError("Không quên được: chưa thấy Ngó Sen được cài trên máy này.");
            else MainWindow.ShowError("Không quên hết được. Thử lại sau, hoặc gửi “Chép thông tin máy” ở trang Kiểm tra máy.");
        }
    }
}
