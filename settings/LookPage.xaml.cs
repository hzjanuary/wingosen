using System;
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
        public ImageSource E { get; set; }
        /// The letters are a shape drawn in the text colour, not a picture.
        public bool Tinted { get; set; }
        public Visibility Picture => Tinted ? Visibility.Collapsed : Visibility.Visible;
        public Visibility Letter => Tinted ? Visibility.Visible : Visibility.Collapsed;
        public override string ToString() => Label;
    }

    public partial class LookPage : Page, ISettingsPage
    {
        bool loading;

        public LookPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            Tray.ItemsSource = new[]
            {
                new TrayChoice { Value = "colour", Label = "Biểu tượng màu", V = Icon("v"), E = Icon("e") },
                new TrayChoice { Value = "letters", Label = "Chữ một màu", V = Icon("v-black"), E = Icon("e-black"), Tinted = true },
            };
            Reload();
        }

        static ImageSource Icon(string name) =>
            new BitmapImage(new Uri($"pack://application:,,,/icons/{name}-40.png"));

        public void Reload()
        {
            loading = true;
            var value = Store.Get("TrayIcon");
            Tray.SelectedItem = Tray.Items.Cast<TrayChoice>().First(c => c.Value == value);
            loading = false;
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnTray(object sender, SelectionChangedEventArgs e)
        {
            if (!loading && Tray.SelectedItem is TrayChoice choice)
                Pages.Save(this, "TrayIcon", choice.Value, "Biểu tượng trên thanh tác vụ");
        }
    }
}
