using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;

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

        bool loading;

        public TypingPage()
        {
            InitializeComponent();
            Method.ItemsSource = Store.Spec("InputMethod").Values;
            Pages.Attach(this);
            Reload();
        }

        /// Shows the saved values without saving them again.
        public void Reload()
        {
            loading = true;
            Method.SelectedItem = Store.Get("InputMethod");
            Example.Text = examples.TryGetValue(Store.Get("InputMethod"), out var ex) ? ex : "";
            var tone = Store.Get("ModernStyle");
            Tone.SelectedItem = Tone.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == tone);
            Select(W2u, Store.Get("W2U"));
            Select(Brackets, Store.Get("BracketTransform"));
            ShowBracketsFor(Store.Get("InputMethod"));
            Slash.IsChecked = Store.Get("RawWordAfterSlash") == "1";
            Period.IsChecked = Store.Get("DoubleSpaceToPeriod") == "1";
            Dash.IsChecked = Store.Get("DoubleHyphenToEmDash") == "1";
            Sentence.IsChecked = Store.CapitalsOn();
            loading = false;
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

        void OnPeriod(object sender, RoutedEventArgs e) =>
            Save("DoubleSpaceToPeriod", Period.IsChecked == true ? "1" : "0", "Hai dấu cách ra dấu chấm");

        void OnDash(object sender, RoutedEventArgs e) =>
            Save("DoubleHyphenToEmDash", Dash.IsChecked == true ? "1" : "0", "Hai gạch nối ra gạch dài");

        void OnSentence(object sender, RoutedEventArgs e)
        {
            if (loading) return;
            var value = Sentence.IsChecked == true ? "1" : "0";
            // Before the save, whose notice makes the input method read both;
            // with the one switch unchanged there is no save to tell it.
            if (Store.ForgetOldCapitals() && Store.Get(Store.Capitals) == value) Tsf.NotifySettingsChanged();
            Save(Store.Capitals, value, "Tự viết hoa đầu câu và đầu dòng");
        }

        void OnBrackets(object sender, SelectionChangedEventArgs e)
        {
            if (Brackets.SelectedItem is ComboBoxItem item) Save("BracketTransform", (string)item.Tag, "Gõ [ ] ra ơ ư");
        }
    }
}
