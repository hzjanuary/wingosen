using System;
using System.Globalization;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace NgoSen.Settings
{
    /// What was learned from typing, opened from Gõ chữ.
    public partial class LearnedPage : Page, ISettingsPage
    {
        public LearnedPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Loaded += (_, _) => Back.Focus();
        }

        public void Reload() => _ = ReadWords();

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnBack(object sender, RoutedEventArgs e) => MainWindow.GoBack(typeof(TypingPage));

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
            WordsPanel.Visibility = words.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            ShowFound();
            if (focused != null) FocusRow(focused.Word, at);
        }

        void ShowFound()
        {
            var wanted = WordSearch.Fold(FindWord.Text);
            var found = words.Where(w => WordSearch.Fold(w).Contains(wanted));
            WordList.ItemsSource = found.Select(w => new WordRow(w)).ToArray();
            NoneFound.Visibility = WordList.Items.Count == 0 && words.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        }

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
                    Text = "Đoán dấu sẽ chỉ đoán theo bảng, như trên máy mới cài. “Chữ của tôi” ở trang Nâng cao vẫn giữ. Việc này không hoàn tác được.",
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
