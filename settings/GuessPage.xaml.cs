using System.Linq;
using System.Windows;
using System.Windows.Controls;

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
            var level = Store.Get("GuessFixStrength");
            Level.SelectedItem = Level.Items.Cast<ComboBoxItem>().FirstOrDefault(i => (string)i.Tag == level)
                ?? Level.Items[0];
            ShowLevel();
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        // The level only matters while fixing is on. The card does not dim
        // its own text, so the label and help line go grey with the box.
        void ShowLevel()
        {
            var on = Fix.IsChecked == true;
            LevelCard.IsEnabled = on;
            LevelLabel.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorPrimaryBrush" : "TextFillColorDisabledBrush");
            LevelHelp.SetResourceReference(TextBlock.ForegroundProperty, on ? "TextFillColorSecondaryBrush" : "TextFillColorDisabledBrush");
        }

        void OnSwitch(object sender, RoutedEventArgs e)
        {
            if (sender == Fix) ShowLevel();
            if (loading) return;
            if (sender == Marks) Pages.Save(this, "GuessDiacritics", Marks.IsChecked == true ? "1" : "0", "Thêm dấu cho chữ gõ không dấu");
            else Pages.Save(this, "FixTypos", Fix.IsChecked == true ? "1" : "0", "Sửa chữ gõ sai");
        }

        void OnLevel(object sender, SelectionChangedEventArgs e)
        {
            if (!loading && Level.SelectedItem is ComboBoxItem item)
                Pages.Save(this, "GuessFixStrength", (string)item.Tag, "Sửa mạnh tay đến đâu");
        }
    }
}
