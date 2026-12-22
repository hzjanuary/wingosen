using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    /// The words the user added, opened from Nâng cao.
    public partial class DictionaryPage : Page, ISettingsPage
    {
        public DictionaryPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Loaded += (_, _) => Back.Focus();
            Reload();
        }

        public void Reload() => ShowDict(Store.GetDictionaryWords());

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnBack(object sender, RoutedEventArgs e) => MainWindow.GoBack(typeof(AdvancedPage));

        /// Says why the words do less than the card promises, if they do.
        void ShowDictNote()
        {
            var note = Store.Get("EnableDictionary") != "1"
                ? (DictList.Items.Count > 0 ? "“Chữ của tôi” đang tắt ở trang Nâng cao nên những chữ bên dưới chưa có tác dụng." : null)
                : Store.Get("AutoNonVnRestore") != "1" ? "“Tự khôi phục từ gõ sai” đang tắt: danh sách này chỉ còn dùng khi đoán và sửa chữ."
                : null;
            DictNote.Text = note ?? "";
            DictNote.Visibility = note == null ? Visibility.Collapsed : Visibility.Visible;
        }

        public sealed class DictEntry
        {
            public DictEntry(string word) { Word = word; }
            public string Word { get; }
            public string DeleteName => $"Xoá “{Word}”";
        }

        void ShowDict(string[] words)
        {
            DictList.ItemsSource = words.Select(w => new DictEntry(w)).ToArray();
            ShowDictNote();
            // The saved list decides whether the draft is new: check it again.
            OnDictWordChanged(null, null);
        }

        /// The word in the box, made ready to store, or null with why not.
        /// Composed as the input method composes it: a pasted e plus U+0301 is é.
        string DictCandidate(out string why)
        {
            why = null;
            if (DictWord.Text.Trim().Length == 0) return null;
            var word = WordRules.DictionaryWord(DictWord.Text);
            if (word == null) { why = $"Chỉ một chữ tiếng Việt, tối đa {WordRules.MaxDictionaryWordChars} chữ cái: không dấu cách, số hay dấu câu."; return null; }
            var saved = Store.GetDictionaryWords();
            if (saved.Contains(word)) { why = $"“{word}” đã có trong danh sách."; return null; }
            if (saved.Length >= WordRules.MaxDictionaryWords) { why = $"Danh sách đã đủ {WordRules.MaxDictionaryWords:N0} chữ: hãy xoá bớt trước."; return null; }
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

        void OnDictWheel(object sender, System.Windows.Input.MouseWheelEventArgs e) => Pages.PassWheel(DictList, e);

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
            if (SaveDict(next, $"Đã thêm “{word}” vào Chữ của tôi.")) DictWord.Text = "";
        }

        void OnDictDelete(object sender, RoutedEventArgs e)
        {
            if (((FrameworkElement)sender).DataContext is not DictEntry entry) return;
            SaveDict(Store.GetDictionaryWords().Where(w => w != entry.Word).ToArray(), $"Đã xoá “{entry.Word}” khỏi Chữ của tôi.");
        }

        bool SaveDict(string[] words, string done)
        {
            Saved saved;
            try { saved = Store.SetDictionaryWords(words); }
            catch (System.Exception ex) when (Store.IsWriteError(ex))
            {
                MainWindow.ShowError("Không lưu được Chữ của tôi: Windows không cho ghi cài đặt.");
                return false;
            }
            ShowDict(words);
            MainWindow.ShowDone(done, saved);
            return true;
        }
    }
}
