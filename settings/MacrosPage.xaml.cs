using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using Microsoft.Win32;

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
        // The input method's limits (crates/wingosen-typing/src/macros.rs);
        // a Linux test checks these match it.
        const int MaxKey = 32;
        const int MaxText = 500;
        const int MaxEntries = 2000;
        // Letters other than a to z that Vietnamese typing makes.
        const string VietnameseLetters = "àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ";
        // A full table at its longest lines, with room: a larger file is
        // not a macro table.
        const int MaxImportBytes = 4 * 1024 * 1024;
        // Rows built at once; search reaches the others.
        const int MaxShown = 200;

        List<MacroEntry> entries = new List<MacroEntry>();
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
            entries = Parse(Store.GetMacroLines());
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

        // An abbreviation the input method expands: letters the keyboard
        // types, since a digit or a symbol ends the word before it.
        static bool ValidKey(string key) => key.Length >= 1 && key.Length <= MaxKey && key.All(TypableLetter);

        static bool TypableLetter(char c) =>
            c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || VietnameseLetters.IndexOf(char.ToLowerInvariant(c)) >= 0;

        // One line: a line break would run a half-typed command in a terminal.
        static bool ValidText(string text) => text.Length >= 1 && CodePoints(text) <= MaxText && !text.Any(BreaksLine);

        static bool BreaksLine(char c) => char.IsControl(c) || c == '\u2028' || c == '\u2029';

        // Characters as the input method counts them: a pair of UTF-16 units
        // (an emoji) is one.
        static int CodePoints(string text) => text.Count(c => !char.IsLowSurrogate(c));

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

        static bool SameKey(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

        int Find(string key) => entries.FindIndex(e => SameKey(e.Key, key));

        void ShowExample()
        {
            CapitalizeExample.Text = Capitalize.IsChecked == true
                ? "vn → việt nam    Vn → Việt Nam    VN → VIỆT NAM"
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
            Empty.Text = entries.Count == 0 ? "Chưa có gõ tắt nào. Thêm ở trên, hoặc nhập từ tệp."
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
                key.Length > 0 && !key.All(TypableLetter) ? "Chữ tắt chỉ gồm chữ cái tiếng Việt hoặc tiếng Anh: số, dấu cách hay dấu câu sẽ kết thúc chữ trước khi gõ xong."
                : text.Any(BreaksLine) ? "Chữ thay chỉ được một dòng."
                : CodePoints(text) > MaxText ? $"Chữ thay dài {CodePoints(text)} ký tự, tối đa {MaxText}."
                : replaces ? $"“{entries[other].Key}” đã có, thay bằng “{entries[other].Text}”. Bấm {AddButton.Content} để đổi."
                : !room ? $"Bảng đã đủ {MaxEntries} gõ tắt."
                : "Chữ tắt chỉ gồm chữ cái, tối đa 32. Trong chữ thay, $DATE ra ngày hôm nay, $TIME ra giờ.";
        }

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
                Filter = "Bảng gõ tắt (*.tsv;*.txt)|*.tsv;*.txt|Mọi tệp (*.*)|*.*",
            };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            string[] lines;
            // Strict: a file in an older Vietnamese encoding would otherwise
            // come in with its letters replaced by question marks. Decoded by
            // hand: reading with an encoding swaps it for a lax one at a BOM.
            try
            {
                if (new FileInfo(dialog.FileName).Length > MaxImportBytes)
                {
                    MainWindow.ShowError($"Tệp này quá lớn cho một bảng gõ tắt (tối đa {MaxEntries} dòng).");
                    return;
                }
                var bytes = File.ReadAllBytes(dialog.FileName);
                var bom = bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF ? 3 : 0;
                var text = new UTF8Encoding(false, true).GetString(bytes, bom, bytes.Length - bom);
                lines = text.Split(new[] { "\r\n", "\n", "\r" }, StringSplitOptions.None);
            }
            catch (DecoderFallbackException)
            {
                MainWindow.ShowError("Tệp này không phải UTF-8. Lưu lại tệp dạng UTF-8 rồi nhập lại.");
                return;
            }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
            {
                MainWindow.ShowError("Không đọc được tệp này.");
                return;
            }
            var next = entries.ToList();
            int added = 0, skipped = 0;
            foreach (var raw in lines)
            {
                var line = raw.Trim('﻿');
                if (line.Trim().Length == 0 || line.StartsWith("#")) continue;
                // A tab between the two; failing that a colon, as other
                // Vietnamese input methods write their tables.
                var cut = line.IndexOf('\t');
                if (cut < 0) cut = line.IndexOf(':');
                var key = cut > 0 ? line.Substring(0, cut).Trim() : "";
                var fits = next.Count < MaxEntries || next.Any(x => SameKey(x.Key, key));
                if (cut > 0 && fits && Merge(next, key, line.Substring(cut + 1))) added++;
                else skipped++;
            }
            if (added == 0)
            {
                MainWindow.ShowError("Tệp không có dòng gõ tắt nào dùng được: mỗi dòng cần chữ tắt, dấu Tab rồi chữ thay.");
                return;
            }
            Save(next, $"Đã nhập {added} gõ tắt." + (skipped > 0 ? $" Bỏ qua {skipped} dòng không dùng được." : ""));
        }

        void OnExport(object sender, RoutedEventArgs e)
        {
            var dialog = new SaveFileDialog
            {
                Title = "Lưu gõ tắt ra tệp",
                FileName = "go-tat.tsv",
                Filter = "Bảng gõ tắt (*.tsv)|*.tsv",
            };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            try { File.WriteAllLines(dialog.FileName, entries.Select(x => x.Key + "\t" + x.Text), new UTF8Encoding(false)); }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
            {
                MainWindow.ShowError("Không ghi được tệp này.");
                return;
            }
            MainWindow.ShowNote($"Đã lưu {entries.Count} gõ tắt ra {Path.GetFileName(dialog.FileName)}.");
        }
    }
}
