using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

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
            Charset.ItemsSource = Store.Spec("OutputCharset").Values;
            VietnameseHelp.Text = VietnameseLine;
            typing = new TypingState(ShowVietnamese);
            Pages.Attach(this);
            Loaded += (_, _) => typing.Start(Window.GetWindow(this));
            Unloaded += (_, _) => typing.Stop();
            Reload();
        }

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            Method.SelectedItem = Store.Get("InputMethod");
            Charset.SelectedItem = Store.Get("OutputCharset");
            Example.Text = examples.TryGetValue(Store.Get("InputMethod"), out var ex) ? ex : "";
            var tone = Store.Get("ModernStyle");
            Tone.SelectedItem = Tone.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == tone);
            Select(W2u, Store.Get("W2U"));
            Select(Brackets, Store.Get("BracketTransform"));
            ShowBracketsFor(Store.Get("InputMethod"));
            Slash.IsChecked = Store.Get("RawWordAfterSlash") == "1";
            Restore.IsChecked = Store.Get("AutoNonVnRestore") == "1";
            Dict.IsChecked = Store.Get("EnableDictionary") == "1";
            ShowDict(Store.GetDictionaryWords());
            DictNeedsRestore.Visibility = Restore.IsChecked == true ? Visibility.Collapsed : Visibility.Visible;
            Period.IsChecked = Store.Get("DoubleSpaceToPeriod") == "1";
            Dash.IsChecked = Store.Get("DoubleHyphenToEmDash") == "1";
            Sentence.IsChecked = Store.Get(Store.Capitals) == "1";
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
                    ? "Không tắt được: Windows không có bàn phím nào khác để chuyển sang. Hãy thêm tiếng Anh trong Cài đặt Windows, mục Thời gian & ngôn ngữ."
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
                ShowBracketsFor(name);
                Save("InputMethod", name, "Kiểu gõ");
            }
        }

        void OnCharset(object sender, SelectionChangedEventArgs e)
        {
            if (Charset.SelectedItem is string name) Save("OutputCharset", name, "Bảng mã");
        }

        void OnTone(object sender, SelectionChangedEventArgs e)
        {
            if (Tone.SelectedItem is ComboBoxItem item) Save("ModernStyle", (string)item.Tag, "Cách bỏ dấu");
        }

        // The Microsoft layout types ư ơ on [ ] whatever the setting says.
        void ShowBracketsFor(string method)
        {
            bool layout = method == "Microsoft layout";
            Brackets.IsEnabled = !layout;
            BracketHelp.Text = layout
                ? "Kiểu Microsoft tự gõ [ ] ra ư ơ."
                : "{ } ra Ơ Ư. Cần gõ dấu ngoặc thì chọn Không.";
        }

        // Store.Get gives one of the box's tags: the table's values.
        static void Select(ComboBox box, string value) =>
            box.SelectedItem = box.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == value);

        void OnW2u(object sender, SelectionChangedEventArgs e)
        {
            if (W2u.SelectedItem is ComboBoxItem item) Save("W2U", (string)item.Tag, "Gõ w ra ư");
        }

        void OnSlash(object sender, RoutedEventArgs e) =>
            Save("RawWordAfterSlash", Slash.IsChecked == true ? "1" : "0", "Gõ nguyên chữ bắt đầu bằng /");

        void OnRestore(object sender, RoutedEventArgs e)
        {
            DictNeedsRestore.Visibility = Restore.IsChecked == true ? Visibility.Collapsed : Visibility.Visible;
            Save("AutoNonVnRestore", Restore.IsChecked == true ? "1" : "0", "Tự khôi phục từ gõ sai");
        }

        void OnDict(object sender, RoutedEventArgs e) =>
            Save("EnableDictionary", Dict.IsChecked == true ? "1" : "0", "Từ điển tuỳ chỉnh");

        public sealed class DictEntry
        {
            public DictEntry(string word) { Word = word; }
            public string Word { get; }
            public string DeleteName => $"Xoá “{Word}”";
        }

        void ShowDict(string[] words)
        {
            DictList.ItemsSource = words.Select(w => new DictEntry(w)).ToArray();
            // The saved list decides whether the draft is new: check it again.
            OnDictWordChanged(null, null);
        }

        /// The word in the box, made ready to store, or null with why not.
        /// Composed as the input method composes it: a pasted e plus U+0301 is é.
        string DictCandidate(out string why)
        {
            why = null;
            if (DictWord.Text.Trim().Length == 0) return null;
            var word = Store.DictionaryWord(DictWord.Text);
            if (word == null) { why = $"Chỉ một chữ tiếng Việt, tối đa {Store.MaxDictionaryWordChars} chữ cái: không dấu cách, số hay dấu câu."; return null; }
            var saved = Store.GetDictionaryWords();
            if (saved.Contains(word)) { why = $"“{word}” đã có trong danh sách."; return null; }
            if (saved.Length >= Store.MaxDictionaryWords) { why = $"Danh sách đã đủ {Store.MaxDictionaryWords:N0} chữ: hãy xoá bớt trước."; return null; }
            return word;
        }

        void OnDictWordChanged(object sender, TextChangedEventArgs e)
        {
            var word = DictCandidate(out var why);
            DictAdd.IsEnabled = word != null;
            DictHint.Text = why ?? "";
            DictHint.Visibility = why == null ? Visibility.Collapsed : Visibility.Visible;
        }

        // The box keeps one line of a paste and drops the rest: a paste of
        // several lines is refused whole instead.
        void OnDictPaste(object sender, DataObjectPastingEventArgs e)
        {
            if (!(e.DataObject.GetData(DataFormats.UnicodeText) is string text) || text.IndexOfAny(new[] { '\r', '\n' }) < 0) return;
            e.CancelCommand();
            var line = text.Trim();
            if (line.IndexOfAny(new[] { '\r', '\n' }) >= 0)
            {
                DictHint.Text = "Chỉ dán một chữ mỗi lần.";
                DictHint.Visibility = Visibility.Visible;
                return;
            }
            // A word copied with its line break: the word alone goes in.
            DictWord.SelectedText = line;
            DictWord.CaretIndex = DictWord.SelectionStart + line.Length;
            DictWord.SelectionLength = 0;
        }

        // At the top or bottom of the word list, or with nothing to scroll,
        // the wheel scrolls the page instead.
        void OnDictWheel(object sender, System.Windows.Input.MouseWheelEventArgs e)
        {
            if (!(VisualTreeHelper.GetChild(DictList, 0) is ScrollViewer inner)) return;
            bool up = e.Delta > 0;
            if (up ? inner.VerticalOffset > 0 : inner.VerticalOffset < inner.ScrollableHeight) return;
            e.Handled = true;
            var forward = new System.Windows.Input.MouseWheelEventArgs(e.MouseDevice, e.Timestamp, e.Delta) { RoutedEvent = UIElement.MouseWheelEvent };
            ((UIElement)DictList.Parent).RaiseEvent(forward);
        }

        void OnDictWordKey(object sender, System.Windows.Input.KeyEventArgs e)
        {
            if (e.Key == System.Windows.Input.Key.Enter && DictAdd.IsEnabled) { OnDictAdd(sender, e); e.Handled = true; }
            else if (e.Key == System.Windows.Input.Key.Escape) { DictWord.Text = ""; e.Handled = true; }
        }

        void OnDictAdd(object sender, RoutedEventArgs e)
        {
            var word = DictCandidate(out _);
            if (word == null) return;
            var next = Store.GetDictionaryWords().Append(word).OrderBy(w => w, System.StringComparer.Ordinal).ToArray();
            if (SaveDict(next, $"Đã thêm “{word}” vào từ điển.")) DictWord.Text = "";
        }

        void OnDictDelete(object sender, RoutedEventArgs e)
        {
            if (((FrameworkElement)sender).DataContext is not DictEntry entry) return;
            SaveDict(Store.GetDictionaryWords().Where(w => w != entry.Word).ToArray(), $"Đã xoá “{entry.Word}” khỏi từ điển.");
        }

        bool SaveDict(string[] words, string done)
        {
            Saved saved;
            try { saved = Store.SetDictionaryWords(words); }
            catch (System.Exception ex) when (Store.IsWriteError(ex))
            {
                MainWindow.ShowError("Không lưu được từ điển: Windows không cho ghi cài đặt.");
                return false;
            }
            ShowDict(words);
            MainWindow.ShowDone(done, saved);
            return true;
        }

        void OnPeriod(object sender, RoutedEventArgs e) =>
            Save("DoubleSpaceToPeriod", Period.IsChecked == true ? "1" : "0", "Hai dấu cách ra dấu chấm");

        void OnDash(object sender, RoutedEventArgs e) =>
            Save("DoubleHyphenToEmDash", Dash.IsChecked == true ? "1" : "0", "Hai gạch nối ra gạch dài");

        void OnSentence(object sender, RoutedEventArgs e) =>
            Save(Store.Capitals, Sentence.IsChecked == true ? "1" : "0", "Tự viết hoa đầu câu và đầu dòng");

        void OnBrackets(object sender, SelectionChangedEventArgs e)
        {
            if (Brackets.SelectedItem is ComboBoxItem item) Save("BracketTransform", (string)item.Tag, "Gõ [ ] ra ơ ư");
        }
    }
}
