using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    /// Ways to type with fewer keys.
    public partial class QuickPage : Page, ISettingsPage
    {
        bool loading;

        public QuickPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Reload();
        }

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            Select(W2u, Store.Get("W2U"));
            Select(Brackets, Store.Get("BracketTransform"));
            Finals.IsChecked = Store.Get("ShortFinals") == "1";
            Onsets.IsChecked = Store.Get("ShortOnsets") == "1";
            Period.IsChecked = Store.Get("DoubleSpaceToPeriod") == "1";
            Dash.IsChecked = Store.Get("DoubleHyphenToEmDash") == "1";
            Sentence.IsChecked = Store.Get(Store.Capitals) == "1";
            loading = false;
            ShowFor(Store.Get("InputMethod"));
            ShowSavings();
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        /// What the input method, chosen on another page, leaves to choose here.
        void ShowFor(string method)
        {
            // The Microsoft layout types ư ơ on [ ] whatever the setting says.
            bool layout = method == "Microsoft layout";
            Brackets.IsEnabled = !layout;
            BracketHelp.Text = layout
                ? "Kiểu Microsoft tự gõ [ ] ra ư ơ."
                : "{ } ra Ơ Ư. Cần gõ dấu ngoặc thì chọn Không.";

            bool vni = method == "VNI";
            Finals.IsEnabled = Onsets.IsEnabled = KeySavings.HasShortTyping(method);
            ShortNote.Text = KeySavings.HasShortTyping(method)
                ? "Gõ đủ chữ vẫn ra đúng."
                : "Chưa có tác dụng: chọn Telex hoặc VNI trong Kiểu gõ ở trang Gõ chữ.";
            FinalsHelp.Text = "Cuối chữ, g thay ng, h thay nh, k thay ch. "
                + (vni ? "Vài từ tiếng Anh và mã cũng đổi theo: log ra long, log2 ra lòng." : "Vài từ tiếng Anh cũng đổi theo: log ra long.");
            FinalsExample.Text = vni ? "kho6g → không    ah → anh" : "khoog → không    ah → anh";
            OnsetsHelp.Text = "Đầu chữ, z thay đ, f thay ph, j thay gi, q thay qu. zalo, facebook vẫn giữ nguyên, nhưng "
                + (vni ? "fan1 ra phán." : "fair ra phải.");
            OnsetsExample.Text = vni ? "zi → đi    fai3 → phải" : "zi → đi    jos → gió";
        }

        void ShowSavings()
        {
            bool measured = KeySavings.HasShortTyping(Store.Get("InputMethod"));
            Savings.Visibility = measured ? Visibility.Visible : Visibility.Collapsed;
            Savings.Text = $"Đang bớt khoảng {KeySavings.Percent(Store.Get)}% số phím so với gõ đủ chữ.";
        }

        void Save(string name, string value, string label)
        {
            if (loading) return;
            Pages.Save(this, name, value, label);
            ShowSavings();
        }

        // Store.Get gives one of the box's tags: the table's values.
        static void Select(ComboBox box, string value) =>
            box.SelectedItem = box.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == value);

        void OnW2u(object sender, SelectionChangedEventArgs e)
        {
            if (W2u.SelectedItem is ComboBoxItem item) Save("W2U", (string)item.Tag, "Gõ w ra ư");
        }

        void OnBrackets(object sender, SelectionChangedEventArgs e)
        {
            if (Brackets.SelectedItem is ComboBoxItem item) Save("BracketTransform", (string)item.Tag, "Gõ [ ] ra ơ ư");
        }

        void OnFinals(object sender, RoutedEventArgs e) =>
            Save("ShortFinals", Finals.IsChecked == true ? "1" : "0", "Âm cuối một phím");

        void OnOnsets(object sender, RoutedEventArgs e) =>
            Save("ShortOnsets", Onsets.IsChecked == true ? "1" : "0", "Phụ âm đầu một phím");

        void OnPeriod(object sender, RoutedEventArgs e) =>
            Save("DoubleSpaceToPeriod", Period.IsChecked == true ? "1" : "0", "Hai dấu cách ra dấu chấm");

        void OnDash(object sender, RoutedEventArgs e) =>
            Save("DoubleHyphenToEmDash", Dash.IsChecked == true ? "1" : "0", "Hai gạch nối ra gạch dài");

        void OnSentence(object sender, RoutedEventArgs e) =>
            Save(Store.Capitals, Sentence.IsChecked == true ? "1" : "0", "Tự viết hoa đầu câu và đầu dòng");
    }
}
