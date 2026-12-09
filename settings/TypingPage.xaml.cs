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
                Save("InputMethod", name, "Kiểu gõ");
            }
        }

        void OnTone(object sender, SelectionChangedEventArgs e)
        {
            if (Tone.SelectedItem is ComboBoxItem item) Save("ModernStyle", (string)item.Tag, "Cách bỏ dấu");
        }
    }
}
