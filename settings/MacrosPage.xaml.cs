using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Microsoft.Win32;
using static NgoSen.Settings.MacroRules;

namespace NgoSen.Settings
{
    /// One line of the macro table, as the list shows it.
    sealed class MacroEntry
    {
        public string Key { get; set; }
        public string Text { get; set; }
        public string EditName => $"Sửa gõ tắt {Key}";
        public string DeleteName => $"Xoá gõ tắt {Key}";
    }

    public partial class MacrosPage : Page, ISettingsPage
    {
        // A full table at its longest lines, with room: a larger file is
        // not a macro table.
        const int MaxImportBytes = 4 * 1024 * 1024;
        // Rows built at once; search reaches the others.
        const int MaxShown = 200;

        List<MacroEntry> entries = new List<MacroEntry>();
        // A file's macros for keys the user has with another text, offered
        // until the table changes.
        List<MacroPair> fileDiffers;
        // The key of the line being edited; null when adding.
        string editing;
        bool loading;

        public MacrosPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Reload();
            // Apps keep abbreviations while the window is in the background:
            // show them on coming back.
            Window window = null;
            EventHandler activated = (_, _) => ShowChat();
            Loaded += (_, _) =>
            {
                window = Window.GetWindow(this);
                if (window != null) window.Activated += activated;
            };
            Unloaded += (_, _) =>
            {
                if (window != null) window.Activated -= activated;
                window = null;
            };
        }

        public void Reload()
        {
            loading = true;
            On.IsChecked = Store.Get("Macros") == "1";
            Capitalize.IsChecked = Store.Get("CapitalizeMacros") == "1";
            ChatOn.IsChecked = Store.Get("ChatShorthand") == "1";
            var stored = Parse(Store.GetMacroLines());
            // Coming back to the window reloads: an offer stays while the
            // table it was made for does.
            if (!stored.Select(x => x.Key + "\t" + x.Text).SequenceEqual(entries.Select(x => x.Key + "\t" + x.Text)))
                ShowFileDiffers(null);
            entries = stored;
            if (editing != null && Find(editing) < 0) StopEditing();
            ShowExample();
            ShowList();
            ShowEditState();
            ShowChat();
            loading = false;
        }

        /// The line on what is kept as typed, and the list when it is open:
        /// read from the counts file each time, since apps change it.
        void ShowChat()
        {
            var list = ChatShorthand.Entries(out var error);
            var kept = list.Where(e => e.Kept).Select(e => e.Key).ToList();
            KeptLine.Text = error ?? (kept.Count == 0
                ? "Chưa có chữ nào để nguyên."
                : $"Đang để nguyên: {string.Join(", ", kept)}.");
            if (ChatList.Visibility == Visibility.Visible) ChatList.ItemsSource = list;
        }

        void OnToggleChatList(object sender, RoutedEventArgs e)
        {
            bool open = ChatList.Visibility != Visibility.Visible;
            ChatList.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
            ChatViewButton.Content = open ? "Ẩn danh sách" : "Xem danh sách";
            ChatList.ItemsSource = null;
            if (open) ShowChat();
        }

        void OnKeepOrExpand(object sender, RoutedEventArgs e)
        {
            if (!((sender as FrameworkElement)?.DataContext is ShorthandEntry entry)) return;
            // The row moves when the list is sorted again.
            ChatViewButton.Focus();
            var keep = !entry.Kept;
            try
            {
                if (keep) ChatShorthand.KeepAsTyped(entry.Key);
                else ChatShorthand.ExpandAgain(entry.Key);
                // An app that found no file when it started reads it from now on.
                var applied = Tsf.NotifySettingsChanged();
                var note = keep ? $"“{entry.Key}” để nguyên từ giờ." : $"“{entry.Key}” bung lại từ giờ.";
                // A macro with the same key wins over the abbreviation.
                if (On.IsChecked == true && Find(entry.Key) >= 0)
                    note = $"Chữ viết tắt “{entry.Key}” {(keep ? "để nguyên" : "bung lại")} từ giờ; gõ tắt “{entry.Key}” của bạn vẫn được dùng thay.";
                if (!applied) note += MainWindow.Reopen;
                MainWindow.ShowNote(note);
            }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
            {
                MainWindow.ShowError(keep
                    ? $"Không để nguyên được “{entry.Key}”: tệp đang bận hoặc không ghi được. Thử lại sau."
                    : $"Không bung lại được “{entry.Key}”: tệp đang bận hoặc không ghi được. Thử lại sau.");
            }
            ShowChat();
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        /// The usable lines, as the input method reads them: keys match
        /// without case and the later line wins, in the earlier one's place.
        static List<MacroEntry> Parse(IEnumerable<string> lines)
        {
            var list = new List<MacroEntry>();
            foreach (var line in lines.Take(MaxEntries))
            {
                var tab = line.IndexOf('\t');
                if (tab < 0) continue;
                Merge(list, line.Substring(0, tab), line.Substring(tab + 1));
            }
            return list;
        }

        /// Adds or replaces one line; false when it cannot expand.
        static bool Merge(List<MacroEntry> list, string key, string text)
        {
            if (!ValidKey(key) || !ValidText(text)) return false;
            var at = list.FindIndex(e => SameKey(e.Key, key));
            if (at >= 0) list[at] = new MacroEntry { Key = key, Text = text };
            else list.Add(new MacroEntry { Key = key, Text = text });
            return true;
        }

        int Find(string key) => entries.FindIndex(e => SameKey(e.Key, key));

        void ShowExample()
        {
            CapitalizeExample.Text = Capitalize.IsChecked == true
                ? "vn, Vn → Việt Nam    VN → VIỆT NAM"
                : "vn, Vn, VN → Việt Nam";
        }

        void ShowList()
        {
            var find = Search.Text.Trim();
            // An exact abbreviation comes first, so a long list never hides it.
            var shown = find.Length == 0 ? entries : entries.Where(e =>
                e.Key.IndexOf(find, StringComparison.CurrentCultureIgnoreCase) >= 0 ||
                e.Text.IndexOf(find, StringComparison.CurrentCultureIgnoreCase) >= 0)
                .OrderBy(e => SameKey(e.Key, find) ? 0 : 1).ToList();
            List.ItemsSource = shown.Take(MaxShown).ToList();
            Empty.Text = entries.Count == 0 ? "Chưa có gõ tắt nào. Thêm ở trên, hoặc nhập từ tệp. Đang dùng UniKey? Nhập tệp gõ tắt của nó (ukmacro.txt)."
                : shown.Count == 0 ? $"Không có gõ tắt nào khớp “{find}”."
                : shown.Count > MaxShown ? $"Đang hiện {MaxShown} trong {shown.Count} gõ tắt. Gõ vào ô tìm để thấy các dòng khác."
                : "";
            Empty.Visibility = Empty.Text.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
            ExportButton.IsEnabled = entries.Count > 0;
        }

        /// The button, title and hint for what the two fields hold now.
        void ShowEditState()
        {
            var key = Key.Text;
            var text = Text.Text;
            var other = Find(key);
            var replaces = other >= 0 && (editing == null || !SameKey(editing, key));
            AddButton.Content = editing != null ? "Lưu" : replaces ? "Thay" : "Thêm";
            // A full table still takes a change to a line it has.
            var room = editing != null || other >= 0 || entries.Count < MaxEntries;
            AddButton.IsEnabled = ValidKey(key) && ValidText(text) && room;
            EditTitle.Text = editing != null ? $"Sửa gõ tắt “{editing}”" : "Thêm gõ tắt";
            CancelButton.Visibility = editing != null ? Visibility.Visible : Visibility.Collapsed;
            EditHint.Text =
                key.Length > 0 && !ValidKey(key) ? KeyRule
                : text.Any(BreaksLine) ? "Chữ thay chỉ được một dòng."
                : CodePoints(text) > MaxText ? $"Chữ thay dài {CodePoints(text)} ký tự, tối đa {MaxText}."
                : replaces ? $"“{entries[other].Key}” đã có, thay bằng “{entries[other].Text}”. Bấm {AddButton.Content} để đổi."
                : !room ? $"Bảng đã đủ {MaxEntries} gõ tắt."
                : SymbolKey(key) ? "Chữ tắt có ký hiệu đổi khi gõ ở đầu một từ rồi gõ dấu cách. Ở ô gạch chân chữ đang gõ (trình duyệt, Electron, Word) thì chưa đổi."
                : "Chữ tắt là chữ cái, hoặc ký hiệu như >= hay g.h, tối đa 32. Trong chữ thay, $DATE ra ngày hôm nay, $TIME ra giờ.";
        }

        const string KeyRule = "Chữ tắt chỉ gồm chữ cái, hoặc gồm ký hiệu trên bàn phím như >=, có thể trộn chữ không dấu và số như g.h. Không dùng dấu cách hay dấu hai chấm, không bắt đầu bằng # hoặc ;.";

        void OnSwitch(object sender, RoutedEventArgs e)
        {
            if (sender == Capitalize) ShowExample();
            if (loading) return;
            if (sender == On) Pages.Save(this, "Macros", On.IsChecked == true ? "1" : "0", "Gõ tắt");
            else if (sender == Capitalize) Pages.Save(this, "CapitalizeMacros", Capitalize.IsChecked == true ? "1" : "0", "Viết hoa theo chữ tắt");
            else Pages.Save(this, "ChatShorthand", ChatOn.IsChecked == true ? "1" : "0", "Bung chữ viết tắt khi chat");
        }

        void OnEditChanged(object sender, TextChangedEventArgs e) => ShowEditState();

        void OnEditKey(object sender, KeyEventArgs e)
        {
            if (e.Key == System.Windows.Input.Key.Enter && AddButton.IsEnabled)
            {
                OnAdd(sender, e);
                e.Handled = true;
            }
            else if (e.Key == System.Windows.Input.Key.Escape && editing != null)
            {
                OnCancel(sender, e);
                e.Handled = true;
            }
        }

        void OnAdd(object sender, RoutedEventArgs e)
        {
            var key = Key.Text;
            var text = Text.Text;
            if (!ValidKey(key) || !ValidText(text)) return;
            var next = entries.ToList();
            string done;
            if (editing != null)
            {
                // A changed key renames the line; one that matches another
                // line takes its place.
                next.RemoveAll(x => SameKey(x.Key, key) && !SameKey(x.Key, editing));
                var at = next.FindIndex(x => SameKey(x.Key, editing));
                if (at >= 0) next[at] = new MacroEntry { Key = key, Text = text };
                else next.Add(new MacroEntry { Key = key, Text = text });
                done = $"Đã lưu gõ tắt “{key}”.";
            }
            else
            {
                done = Find(key) >= 0 ? $"Đã thay gõ tắt “{key}”." : $"Đã thêm gõ tắt “{key}”.";
                Merge(next, key, text);
            }
            if (!Save(next, done)) return;
            StopEditing();
            Key.Focus();
        }

        void OnCancel(object sender, RoutedEventArgs e)
        {
            StopEditing();
            Key.Focus();
        }

        void StopEditing()
        {
            editing = null;
            Key.Text = "";
            Text.Text = "";
            // Emptied by the page, not typed: Ctrl+Z goes on to the window,
            // which undoes the change just saved.
            foreach (var box in new TextBox[] { Key, Text })
            {
                box.IsUndoEnabled = false;
                box.IsUndoEnabled = true;
            }
            ShowEditState();
        }

        void OnEdit(object sender, RoutedEventArgs e)
        {
            if (((FrameworkElement)sender).DataContext is not MacroEntry entry) return;
            editing = entry.Key;
            Key.Text = entry.Key;
            Text.Text = entry.Text;
            ShowEditState();
            Text.Focus();
            Text.CaretIndex = Text.Text.Length;
        }

        void OnDelete(object sender, RoutedEventArgs e)
        {
            if (((FrameworkElement)sender).DataContext is not MacroEntry entry) return;
            var next = entries.Where(x => !SameKey(x.Key, entry.Key)).ToList();
            if (editing != null && SameKey(editing, entry.Key)) StopEditing();
            Save(next, $"Đã xoá gõ tắt “{entry.Key}”.");
        }

        void OnSearch(object sender, TextChangedEventArgs e) => ShowList();

        /// Writes the table and shows what changed, with Undo.
        bool Save(List<MacroEntry> next, string done)
        {
            Saved saved;
            try { saved = Store.SetMacroLines(next.Select(x => x.Key + "\t" + x.Text).ToArray()); }
            catch (Exception ex) when (Store.IsWriteError(ex))
            {
                Reload();
                MainWindow.ShowError("Không lưu được gõ tắt: Windows không cho ghi cài đặt.");
                return false;
            }
            entries = next;
            ShowFileDiffers(null);
            ShowList();
            ShowEditState();
            MainWindow.ShowDone(done, saved);
            return true;
        }

        void OnImport(object sender, RoutedEventArgs e)
        {
            var dialog = new OpenFileDialog
            {
                Title = "Nhập gõ tắt từ tệp",
                Filter = "Bảng gõ tắt (*.txt;*.tsv)|*.txt;*.tsv|Mọi tệp (*.*)|*.*",
            };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            // An offer from an earlier file must not outlive picking another.
            ShowFileDiffers(null);
            var name = Path.GetFileName(dialog.FileName);
            string text;
            try
            {
                if (new FileInfo(dialog.FileName).Length > MaxImportBytes)
                {
                    MainWindow.ShowError($"Tệp “{name}” quá lớn cho một bảng gõ tắt (tối đa {MaxEntries} dòng).");
                    return;
                }
                text = MacroFile.Decode(File.ReadAllBytes(dialog.FileName));
            }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
            {
                MainWindow.ShowError($"Không đọc được tệp “{name}”.");
                return;
            }
            if (text == null)
            {
                MainWindow.ShowError($"Tệp “{name}” không phải chữ Unicode. Nếu tệp từ UniKey, mở bảng gõ tắt trong UniKey, lưu lại rồi nhập tệp đó.");
                return;
            }
            var skipped = new List<int>();
            var found = MacroFile.Parse(text, skipped);
            if (found.Count == 0)
            {
                MainWindow.ShowError($"Không thấy gõ tắt nào trong “{name}”. Mỗi dòng cần chữ tắt, dấu hai chấm rồi chữ thay, ví dụ hn:Hà Nội.");
                return;
            }
            var merged = MacroFile.Merge(entries.Select(x => new MacroPair(x.Key, x.Text)), found);
            var details = new List<string>();
            if (merged.Differing.Count > 0)
                details.Add($"Giữ chữ của bạn ở chỗ tệp ghi khác: {MacroFile.Some(merged.Differing.Select(p => p.Key).ToList())}.");
            if (merged.NoRoom > 0)
                details.Add($"Bảng đã đủ {MaxEntries} gõ tắt: {merged.NoRoom} gõ tắt trong tệp chưa thêm được.");
            if (skipped.Count > 0)
                details.Add($"Bỏ qua dòng không phải gõ tắt: {MacroFile.Some(skipped)}.");
            if (merged.AddedSymbols > 0)
                details.Add($"{merged.AddedSymbols} gõ tắt có ký hiệu chưa đổi ở ô gạch chân chữ đang gõ (trình duyệt, Electron, Word).");
            var said = string.Join(" ", details);
            if (merged.Added > 0)
            {
                if (!Save(ToEntries(merged.Entries), $"Đã thêm {merged.Added} gõ tắt từ “{name}”." + (said.Length > 0 ? " " + said : ""))) return;
            }
            else
            {
                var note = merged.Differing.Count == 0 && merged.NoRoom == 0
                    ? $"Không có gì để thêm từ “{name}”: bạn đã có mọi gõ tắt trong tệp."
                    : $"Không thêm gõ tắt nào từ “{name}”.";
                MainWindow.ShowNote(note + (said.Length > 0 ? " " + said : ""));
            }
            // Offered after Save, which forgets an older offer.
            ShowFileDiffers(merged.Differing);
        }

        static List<MacroEntry> ToEntries(IEnumerable<MacroPair> pairs) =>
            pairs.Select(p => new MacroEntry { Key = p.Key, Text = p.Text }).ToList();

        void ShowFileDiffers(List<MacroPair> differing)
        {
            fileDiffers = differing != null && differing.Count > 0 ? differing : null;
            FileDiffers.Visibility = fileDiffers == null ? Visibility.Collapsed : Visibility.Visible;
            if (fileDiffers != null)
                FileDiffersText.Text = $"Tệp ghi khác ở: {MacroFile.Some(fileDiffers.Select(p => p.Key).ToList())}.";
        }

        void OnTakeFromFile(object sender, RoutedEventArgs e)
        {
            if (fileDiffers == null) return;
            var keys = fileDiffers.Select(p => p.Key).ToList();
            var next = MacroFile.TakeFromFile(entries.Select(x => new MacroPair(x.Key, x.Text)), fileDiffers);
            Save(ToEntries(next), $"Đã dùng chữ của tệp cho: {MacroFile.Some(keys)}.");
        }

        async void OnExport(object sender, RoutedEventArgs e)
        {
            var pairs = entries.Select(x => new MacroPair(x.Key, x.Text)).ToList();
            var left = pairs.Count - MacroFile.UnikeyRows(pairs).Count;
            // Which formats the picker offers: when rows would be left out,
            // only the one the user confirmed.
            const string txt = "Bảng gõ tắt UniKey (*.txt)|*.txt";
            const string tsv = "Bảng gõ tắt đầy đủ, chia bằng Tab (*.tsv)|*.tsv";
            var filter = txt + "|" + tsv;
            var tabsFirst = false;
            if (left > 0)
            {
                // Asked before the file is picked, whose dialog then confirms
                // replacing one.
                var ask = new Wpf.Ui.Controls.MessageBox
                {
                    Owner = Window.GetWindow(this),
                    Title = "UniKey không đọc đủ bảng này",
                    Content = new TextBlock
                    {
                        Text = $"{left} gõ tắt không vào được tệp UniKey: chữ tắt quá {MacroFile.UnikeyMaxKey} ký tự, dòng quá dài, có biểu tượng cảm xúc, hoặc bảng quá lớn. Lưu dạng Tab (*.tsv) thì giữ đủ.",
                        TextWrapping = TextWrapping.Wrap,
                    },
                    PrimaryButtonText = "Lưu dạng Tab",
                    SecondaryButtonText = "Vẫn lưu cho UniKey",
                    CloseButtonText = "Huỷ",
                };
                var answer = await ask.ShowDialogAsync();
                if (answer == Wpf.Ui.Controls.MessageBoxResult.None) return;
                tabsFirst = answer == Wpf.Ui.Controls.MessageBoxResult.Primary;
                filter = tabsFirst ? tsv : txt;
            }
            var dialog = new SaveFileDialog
            {
                Title = "Lưu gõ tắt ra tệp",
                FileName = tabsFirst ? Path.ChangeExtension(MacroFile.FileName, ".tsv") : MacroFile.FileName,
                Filter = filter,
            };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            var tabs = left > 0 ? tabsFirst : dialog.FilterIndex == 2;
            try { File.WriteAllBytes(dialog.FileName, tabs ? MacroFile.WriteTabs(pairs) : MacroFile.Write(pairs)); }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
            {
                MainWindow.ShowError("Không ghi được tệp này.");
                return;
            }
            var missing = tabs ? 0 : left;
            var note = $"Đã lưu {pairs.Count - missing} gõ tắt ra {Path.GetFileName(dialog.FileName)}.";
            if (missing > 0) note += $" {missing} gõ tắt không có trong tệp.";
            MainWindow.ShowNote(note);
        }
    }
}
