using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class KeysPage : Page, ISettingsPage
    {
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
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        // "d" twice with the key tapped between them stays "dd", not "đ".
        void ShowExample()
        {
            var item = (ComboBoxItem)Lock.SelectedItem;
            var off = (string)item.Tag == "off";
            LockExample.Visibility = off ? Visibility.Collapsed : Visibility.Visible;
            LockExample.Text = off ? "" : $"d, nhấp {item.Content}, d → dd";
        }

        void OnLock(object sender, SelectionChangedEventArgs e)
        {
            if (Lock.SelectedItem is not ComboBoxItem item) return;
            ShowExample();
            if (!loading) Pages.Save(this, "LockWordKey", (string)item.Tag, "Phím chốt chữ");
        }
    }
}
