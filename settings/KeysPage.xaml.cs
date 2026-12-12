using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class KeysPage : Page, ISettingsPage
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

        // What each switch key does, and the apps that lose it.
        static readonly Dictionary<string, string> switchHints = new Dictionary<string, string>
        {
            ["ctrl+shift"] = "Nhấp Ctrl và Shift cùng lúc, không kèm phím khác. Bấm biểu tượng trên thanh tác vụ cũng chuyển.",
            ["alt+z"] = "Bấm Alt+Z, như UniKey. App đang mở không nhận Alt+Z nữa. Máy có NVIDIA GeForce Experience hay app khác giữ Alt+Z cho cả máy thì phím này không chuyển được: đổi phím trong app đó hoặc chọn phím khác. Bấm biểu tượng trên thanh tác vụ cũng chuyển.",
            ["ctrl+space"] = "Bấm Ctrl+Space. VS Code và các app dùng Ctrl+Space để gợi ý không nhận phím này nữa. Bấm biểu tượng trên thanh tác vụ cũng chuyển.",
            ["off"] = "Chỉ chuyển bằng cách bấm biểu tượng trên thanh tác vụ.",
        };

        bool loading;

        public KeysPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Reload();
        }

        public void Reload()
        {
            loading = true;
            var key = Store.Get("LockWordKey");
            Lock.SelectedItem = Lock.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == key);
            ShowExample();
            var switchKey = Store.Get("SwitchKey");
            Switch.SelectedItem = Switch.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == switchKey);
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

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

        void OnLock(object sender, SelectionChangedEventArgs e)
        {
            if (Lock.SelectedItem is not ComboBoxItem item) return;
            ShowExample();
            if (!loading) Pages.Save(this, "LockWordKey", (string)item.Tag, "Phím chốt chữ");
        }

        void OnSwitch(object sender, SelectionChangedEventArgs e)
        {
            if (Switch.SelectedItem is not ComboBoxItem item) return;
            SwitchHint.Text = switchHints[(string)item.Tag];
            if (!loading) Pages.Save(this, "SwitchKey", (string)item.Tag, "Phím chuyển Anh/Việt");
        }
    }
}
