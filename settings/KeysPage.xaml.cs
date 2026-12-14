using System;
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
            // Windows 10 lists the keyboard under Vietnamese as its own entry
            // beside Ngo Sen (Windows 11 hides it).
            Win10Note.Visibility = Environment.OSVersion.Version.Build < 22000 ? Visibility.Visible : Visibility.Collapsed;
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
    }
}
