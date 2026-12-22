using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace NgoSen.Settings
{
    /// One TrayIcon value with the icons it puts in the taskbar.
    public sealed class TrayChoice
    {
        public string Value { get; set; }
        public string Label { get; set; }
        public ImageSource V { get; set; }
        /// The letters are a shape drawn in the text colour, not a picture.
        public bool Tinted { get; set; }
        public Visibility Picture => Tinted ? Visibility.Collapsed : Visibility.Visible;
        public Visibility Letter => Tinted ? Visibility.Visible : Visibility.Collapsed;
        public override string ToString() => Label;
    }

    /// Settings few people change, in groups that open.
    public partial class AdvancedPage : Page, ISettingsPage
    {
        // Per input method: the first key, the key after the tap, and what
        // they stay as. Without the tap they combine (đ, á). A Linux test
        // (crates/wingosen-typing/tests/lock_examples.rs) types each one.
        static readonly Dictionary<string, (string, string, string)> examples = new Dictionary<string, (string, string, string)>
        {
            ["Telex"] = ("d", "d", "dd"),
            ["VNI"] = ("d", "9", "d9"),
            ["Telex + VNI"] = ("d", "d", "dd"),
            ["Telex + VNI + VIQR"] = ("d", "d", "dd"),
            ["VIQR"] = ("d", "d", "dd"),
            ["Microsoft layout"] = ("a", "8", "a8"),
        };

        // Kept while the window is open: the page is made again each time.
        static readonly HashSet<string> opened = new HashSet<string> { "WordGroup" };

        bool loading;

        public AdvancedPage()
        {
            InitializeComponent();
            foreach (var group in Body.Children.OfType<Wpf.Ui.Controls.CardExpander>())
            {
                group.IsExpanded = opened.Contains(group.Name);
                group.Expanded += (_, _) => opened.Add(group.Name);
                group.Collapsed += (_, _) => opened.Remove(group.Name);
            }
            Charset.ItemsSource = Store.Spec("OutputCharset").Values;
            Tray.ItemsSource = new[]
            {
                new TrayChoice { Value = "colour", Label = "Biểu tượng màu", V = Icon("v") },
                new TrayChoice { Value = "letters", Label = "Chữ một màu", V = Icon("v-black"), Tinted = true },
                new TrayChoice { Value = "hidden", Label = "Không hiện" },
            };
            Pages.Attach(this);
            Loaded += (_, _) =>
            {
                // Later: a group shows its content only once it is drawn open.
                if (MainWindow.CameBack())
                    Dispatcher.BeginInvoke(new Action(() => ShowDict.Focus()), System.Windows.Threading.DispatcherPriority.ContextIdle);
            };
            Reload();
        }

        static ImageSource Icon(string name) =>
            new BitmapImage(new Uri($"pack://application:,,,/icons/{name}-40.png"));

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            // As the input method reads it: only 1 turns marks on.
            Marks.IsChecked = Store.Get("GuessDiacritics") == "1";
            Select(Keep, Store.Get("KeepAfter"));
            Restore.IsChecked = Store.Get("AutoNonVnRestore") == "1";
            Select(Lock, Store.Get("LockWordKey"));
            Charset.SelectedItem = Store.Get("OutputCharset");
            Select(Tone, Store.Get("ModernStyle"));
            Dict.IsChecked = Store.Get("EnableDictionary") == "1";
            Dash.IsChecked = Store.Get("DoubleHyphenToEmDash") == "1";
            var icon = Store.Get("TrayIcon");
            Tray.SelectedItem = Tray.Items.Cast<TrayChoice>().First(c => c.Value == icon);
            ShowKeep();
            ShowExample();
            ShowCharset();
            ShowTray();
            loading = false;
        }

        // Store.Get gives one of the box's tags: the table's values.
        static void Select(ComboBox box, string value) =>
            box.SelectedItem = box.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == value);

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        // The count only matters while something learns.
        void ShowKeep()
        {
            var counts = (Marks.IsChecked == true || Store.Get("FixTypos") == "1") && Store.Get("LearnDiacritics") != "0";
            Keep.IsEnabled = counts;
            KeepHelp.Text = counts
                ? "Chữ Đoán dấu đã đổi mà bạn bấm Backspace trả lại đủ số lần này thì từ đó về sau giữ nguyên như gõ."
                : "Chỉ dùng khi bật Đoán dấu, và Học từ chữ bạn gõ ở trang Gõ chữ.";
        }

        // In the group's header, so a legacy charset left on is seen while closed.
        void ShowCharset() => CharsetLine.Text = $"Đang dùng {Charset.SelectedItem}, {(Tone.SelectedIndex == 0 ? "bỏ dấu kiểu mới" : "bỏ dấu kiểu cũ")}";

        // Without the icon, where to look and how to come back here.
        void ShowTray() => TrayHelp.Text = (Tray.SelectedItem as TrayChoice)?.Value == "hidden"
            ? "Xem ENG/VIE của Windows để biết đang gõ tiếng gì. Mở cài đặt từ menu Start."
            : "Nằm cạnh đồng hồ, cho biết đang gõ tiếng Việt (V) hay tiếng Anh (E).";

        // Two keys the tap keeps apart under the chosen input method.
        void ShowExample()
        {
            var item = (ComboBoxItem)Lock.SelectedItem;
            if ((string)item.Tag != "off" && examples.TryGetValue(Store.Get("InputMethod"), out var ex))
            {
                LockExample.Text = $"{ex.Item1}, nhấp {item.Content}, {ex.Item2} → {ex.Item3}";
                LockExample.Visibility = Visibility.Visible;
            }
            else
            {
                LockExample.Visibility = Visibility.Collapsed;
            }
        }

        void Save(string name, string value, string label)
        {
            if (!loading) Pages.Save(this, name, value, label);
        }

        void OnMarks(object sender, RoutedEventArgs e)
        {
            if (loading) return;
            ShowKeep();
            Save("GuessDiacritics", Marks.IsChecked == true ? "1" : "0", "Thêm dấu cho chữ gõ không dấu");
        }

        void OnKeep(object sender, SelectionChangedEventArgs e)
        {
            if (Keep.SelectedItem is ComboBoxItem item) Save("KeepAfter", (string)item.Tag, "Giữ chữ như đã gõ khi trả về");
        }

        void OnRestore(object sender, RoutedEventArgs e) =>
            Save("AutoNonVnRestore", Restore.IsChecked == true ? "1" : "0", "Tự khôi phục từ gõ sai");

        void OnLock(object sender, SelectionChangedEventArgs e)
        {
            if (loading || Lock.SelectedItem is not ComboBoxItem item) return;
            ShowExample();
            Save("LockWordKey", (string)item.Tag, "Phím chốt chữ");
        }

        void OnCharset(object sender, SelectionChangedEventArgs e)
        {
            if (loading || Charset.SelectedItem is not string name) return;
            ShowCharset();
            Save("OutputCharset", name, "Bảng mã");
        }

        void OnTone(object sender, SelectionChangedEventArgs e)
        {
            if (loading || Tone.SelectedItem is not ComboBoxItem item) return;
            ShowCharset();
            Save("ModernStyle", (string)item.Tag, "Cách bỏ dấu");
        }

        void OnDict(object sender, RoutedEventArgs e) =>
            Save("EnableDictionary", Dict.IsChecked == true ? "1" : "0", "Chữ của tôi");

        void OnShowDict(object sender, RoutedEventArgs e) => MainWindow.Open(typeof(DictionaryPage));

        void OnDash(object sender, RoutedEventArgs e) =>
            Save("DoubleHyphenToEmDash", Dash.IsChecked == true ? "1" : "0", "Hai gạch nối ra gạch dài");

        void OnTray(object sender, SelectionChangedEventArgs e)
        {
            if (loading || !(Tray.SelectedItem is TrayChoice choice)) return;
            ShowTray();
            Save("TrayIcon", choice.Value, "Biểu tượng trên thanh tác vụ");
        }
    }
}
