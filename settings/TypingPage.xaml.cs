using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    public partial class TypingPage : Page
    {
        /// The page on screen, for Undo to show the value it put back.
        public static TypingPage Current { get; private set; }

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
            Current = this;
            Unloaded += (_, _) => { if (Current == this) Current = null; };
            Loaded += (_, _) => SetNarrow(Window.GetWindow(this)?.ActualWidth < MainWindow.Narrow);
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

        internal void SetNarrow(bool narrow) =>
            Body.Margin = narrow ? new Thickness(16, 8, 16, 104) : new Thickness(32, 8, 40, 104);

        void Save(string name, string value, string label)
        {
            if (loading || Store.Get(name) == value) return;
            Saved saved;
            try { saved = Store.Set(name, value); }
            catch (Exception e) when (Store.IsWriteError(e))
            {
                Reload();
                MainWindow.ShowError($"Không lưu được “{label}”: Windows không cho ghi cài đặt.");
                return;
            }
            MainWindow.ShowSaved(label, saved);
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
