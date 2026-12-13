using System;
using System.Globalization;
using System.Linq;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;

namespace NgoSen.Settings
{
    /// Chuyển mã: converts pasted text between charsets with the stored
    /// settings, through the input method's DLL so the page and the
    /// conversion hotkey give the same result.
    public partial class ConvertPage : Page, ISettingsPage
    {
        [UnmanagedFunctionPointer(CallingConvention.StdCall, CharSet = CharSet.Unicode)]
        delegate int ConvertFn([In] char[] text, int len, [Out] char[] output, int cap);

        static ConvertFn convert;
        // Looked up once: an older DLL without the export stays so until the
        // window reopens, and each lookup would load it again.
        static bool looked;
        bool loading;

        public ConvertPage()
        {
            InitializeComponent();
            // The core's charsets, as keys.tsv lists them.
            foreach (var name in Store.Spec("ConvertFrom").Values)
            {
                From.Items.Add(name);
                To.Items.Add(name);
            }
            Pages.Attach(this);
            Reload();
        }

        public void Reload()
        {
            loading = true;
            From.SelectedItem = Store.Get("ConvertFrom");
            To.SelectedItem = Store.Get("ConvertTo");
            var c = Store.Get("ConvertCase");
            Case.SelectedItem = Case.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == c);
            Strip.IsChecked = Store.Get("ConvertStripDiacritics") == "1";
            var hotkey = Store.Get("ConvertHotkey");
            Hotkey.SelectedItem = Hotkey.Items.Cast<ComboBoxItem>().First(i => (string)i.Tag == hotkey);
            loading = false;
            Run();
        }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnFrom(object sender, SelectionChangedEventArgs e) => Changed("ConvertFrom", From.SelectedItem as string, "Bảng mã");

        void OnTo(object sender, SelectionChangedEventArgs e) => Changed("ConvertTo", To.SelectedItem as string, "Bảng mã");

        void OnCase(object sender, SelectionChangedEventArgs e) =>
            Changed("ConvertCase", (Case.SelectedItem as ComboBoxItem)?.Tag as string, "Chữ hoa, chữ thường");

        void OnStrip(object sender, RoutedEventArgs e) => Changed("ConvertStripDiacritics", Strip.IsChecked == true ? "1" : "0", "Bỏ dấu");

        void OnHotkey(object sender, SelectionChangedEventArgs e) =>
            Changed("ConvertHotkey", (Hotkey.SelectedItem as ComboBoxItem)?.Tag as string, "Phím chuyển mã");

        void Changed(string name, string value, string label)
        {
            if (loading || value == null) return;
            Pages.Save(this, name, value, label);
            Run();
        }

        // One change, so Undo puts both boxes back.
        void OnSwap(object sender, RoutedEventArgs e)
        {
            if (From.SelectedItem is not string from || To.SelectedItem is not string to) return;
            Pages.Save(this, "Bảng mã", ("ConvertFrom", to), ("ConvertTo", from));
            Reload();
        }

        void OnSource(object sender, TextChangedEventArgs e) => Run();

        void OnPaste(object sender, RoutedEventArgs e)
        {
            string text;
            // Another program may hold the clipboard open for a moment.
            try { text = Clipboard.ContainsText() ? Clipboard.GetText() : null; }
            catch (COMException) { text = null; }
            if (text == null)
            {
                MainWindow.ShowError("Không dán được: trong clipboard không có chữ, hoặc app khác đang giữ nó. Thử lại sau giây lát.");
                return;
            }
            Source.Text = text;
            Source.Focus();
            Source.CaretIndex = text.Length;
        }

        void OnClear(object sender, RoutedEventArgs e)
        {
            Source.Clear();
            Source.Focus();
        }

        void OnCopy(object sender, RoutedEventArgs e)
        {
            if (Result.Text.Length == 0) return;
            try { Clipboard.SetText(Result.Text); }
            catch (COMException)
            {
                MainWindow.ShowError("Không chép được: app khác đang giữ clipboard. Thử lại sau giây lát.");
                return;
            }
            MainWindow.ShowNote("Đã chép kết quả.");
        }

        // Converts the box's text with the saved settings.
        void Run()
        {
            if (Source == null || Result == null) return;
            var text = Source.Text;
            CopyResult.IsEnabled = false;
            if (text.Length == 0)
            {
                Result.Text = "";
                Status.Text = "Kết quả hiện ngay khi dán hoặc gõ.";
                return;
            }
            if (!looked)
            {
                convert = InputMethodDll.Proc<ConvertFn>("NgoSenConvertText");
                looked = InputMethodDll.Installed;
            }
            if (convert == null)
            {
                Result.Text = "";
                Status.Text = InputMethodDll.Installed
                    ? "Bộ gõ đang cài là bản cũ, chưa chuyển mã được. Cài bản mới rồi mở lại cửa sổ này."
                    : "Chưa thấy Ngó Sen được cài trên máy này nên chưa chuyển mã được.";
                return;
            }
            var input = text.ToCharArray();
            var output = new char[input.Length + 16];
            var n = convert(input, input.Length, output, output.Length);
            if (n > output.Length)
            {
                // NCR and C-string charsets write several characters per letter.
                output = new char[n];
                n = convert(input, input.Length, output, output.Length);
            }
            if (n < 0 || n > output.Length)
            {
                Result.Text = "";
                Status.Text = "Không chuyển được đoạn này.";
                return;
            }
            Result.Text = new string(output, 0, n);
            CopyResult.IsEnabled = n > 0;
            Status.Text = $"{new StringInfo(text).LengthInTextElements} ký tự.";
        }
    }
}
