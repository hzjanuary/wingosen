using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    public partial class BackupPage : Page, ISettingsPage
    {
        const string Filter = "Tệp sao lưu (*.json)|*.json|Mọi tệp (*.*)|*.*";

        public BackupPage()
        {
            InitializeComponent();
            Pages.Attach(this);
            // Coming back to the page makes a new one.
            if (waiting != null) OffUntil(waiting);
        }

        // Nothing on it shows a stored value.
        public void Reload() { }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        static string Why(Learned.Result result) =>
            result == Learned.Result.Elevated ? "cửa sổ này đang chạy bằng quyền quản trị. Mở lại Ngó Sen từ Start"
            : result == Learned.Result.NotInstalled || result == Learned.Result.OldBuild ? "bộ gõ trên máy chưa có hoặc là bản cũ. Cài lại Ngó Sen rồi thử lại"
            : "tệp đang bận hoặc không đọc được. Thử lại sau";

        // Reading or adding learned words, for whichever page is shown: a
        // second backup begun meanwhile could be written over by the first.
        static Task waiting;

        void Enable(bool on) => SaveButton.IsEnabled = RestoreButton.IsEnabled = WithLearned.IsEnabled = on;

        async void OffUntil(Task done)
        {
            Enable(false);
            await Task.WhenAny(done);
            Enable(true);
        }

        // Reads or adds the learned words, which waits for the files' lock,
        // with the page off meanwhile. `pressed` then has the keyboard again.
        async Task<Learned.Result> Wait(UIElement pressed, Func<Learned.Result> work)
        {
            Enable(false);
            var task = Task.Run(work);
            waiting = task;
            try { return await task; }
            finally
            {
                waiting = null;
                Enable(true);
                if (IsVisible && Window.GetWindow(this)?.IsActive == true) pressed.Focus();
            }
        }

        async void OnSave(object sender, RoutedEventArgs e)
        {
            var now = DateTime.Now;
            var dialog = new SaveFileDialog { Title = "Sao lưu ra tệp", FileName = Backup.FileName(now), Filter = Filter };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            string learned = null;
            if (WithLearned.IsChecked == true)
            {
                var read = await Wait(SaveButton, () => Learned.Text(out learned));
                // Asked for, so not left out without a word.
                if (read != Learned.Result.Done)
                {
                    MainWindow.ShowError($"Chưa sao lưu: không lấy được chữ đã học, {Why(read)}.");
                    return;
                }
            }
            byte[] bytes;
            // Read before the file is touched: a backup that cannot hold
            // everything is not made.
            try
            {
                var data = Backup.Take(Store.ForBackup, Store.Specs(), ChatShorthand.Keys);
                data.Learned = learned;
                bytes = Backup.Write(data, Machine.Version().Version, now);
            }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                MainWindow.ShowError("Chưa sao lưu: có phần cài đặt đang bận hoặc không đọc được. Thử lại sau.");
                return;
            }
            if (bytes.Length > Backup.MaxBytes)
            {
                MainWindow.ShowError("Chưa sao lưu: chữ đã học quá nhiều cho một tệp. Bỏ chọn “Kèm chữ đã học” rồi thử lại.");
                return;
            }
            // Beside the file first: a full disk must not cost an older backup
            // the user chose to replace.
            var part = $"{dialog.FileName}.{Guid.NewGuid():N}.part";
            try
            {
                File.WriteAllBytes(part, bytes);
                if (File.Exists(dialog.FileName)) File.Replace(part, dialog.FileName, null);
                else File.Move(part, dialog.FileName);
            }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                try { File.Delete(part); }
                catch (Exception again) when (Backup.IsStoreError(again)) { }
                MainWindow.ShowError("Không ghi được tệp này. Thử lưu vào thư mục khác.");
                return;
            }
            MainWindow.ShowNote($"Đã sao lưu ra “{Path.GetFileName(dialog.FileName)}”{(learned == null ? "" : learned.Length > 0 ? ", kèm chữ đã học" : "; chưa có chữ nào đã học")}.");
        }

        async void OnRestore(object sender, RoutedEventArgs e)
        {
            var dialog = new OpenFileDialog { Title = "Khôi phục từ tệp", Filter = Filter };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            var name = Path.GetFileName(dialog.FileName);
            BackupData data;
            try
            {
                if (new FileInfo(dialog.FileName).Length > Backup.MaxBytes)
                {
                    MainWindow.ShowError($"Tệp “{name}” quá lớn để là tệp sao lưu của Ngó Sen. Chưa đổi gì.");
                    return;
                }
                data = Backup.Read(File.ReadAllBytes(dialog.FileName), Store.Specs(), ChatShorthand.Keys, LinuxBackup.Bundled);
            }
            catch (BackupFileException ex)
            {
                MainWindow.ShowError(ex.Message);
                return;
            }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                MainWindow.ShowError($"Không đọc được tệp “{name}”. Chưa đổi gì.");
                return;
            }
            var add = false;
            if (data.Learned != null)
            {
                // Asked first, as nothing takes them back out one by one.
                var ask = new Wpf.Ui.Controls.MessageBox
                {
                    Owner = Window.GetWindow(this),
                    Title = "Thêm cả chữ đã học trong tệp?",
                    Content = new TextBlock
                    {
                        Text = "Chữ đã học được thêm vào những gì máy này đã học. Phần này không hoàn tác được; cài đặt và các bảng thì hoàn tác được.",
                        TextWrapping = TextWrapping.Wrap,
                    },
                    PrimaryButtonText = "Cả chữ đã học",
                    SecondaryButtonText = "Chỉ cài đặt",
                    CloseButtonText = "Huỷ",
                };
                var answer = await ask.ShowDialogAsync();
                if (answer == Wpf.Ui.Controls.MessageBoxResult.None) return;
                add = answer == Wpf.Ui.Controls.MessageBoxResult.Primary;
            }
            List<BackupChange> changes;
            try { changes = Store.Restore(data); }
            catch (BackupHalfDoneException ex)
            {
                Tsf.NotifySettingsChanged();
                if (ex.Left.Count > 0)
                {
                    MainWindow.ShowRestored("Khôi phục bị dừng giữa chừng: Windows không cho ghi. Một phần cài đặt đã đổi. Bấm Hoàn tác để trả lại phần đó.", ex.Left);
                    return;
                }
                MainWindow.ShowError("Khôi phục bị dừng giữa chừng: Windows không cho ghi. Một phần cài đặt đã đổi; hãy thử khôi phục lại.");
                return;
            }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                // The values written first were put back, but an app may have
                // read them meanwhile.
                Tsf.NotifySettingsChanged();
                MainWindow.ShowError("Không khôi phục được: cài đặt đang bận hoặc Windows không cho ghi. Mọi thứ vẫn như trước.");
                return;
            }
            var skipped = data.Skipped > 0 ? $" Bỏ qua {data.Skipped} mục bản này không dùng được." : "";
            if (data.FromLinux) skipped += " Chế độ từng app, emoji, cách gõ tự đặt và phím tắt của Linux không chuyển sang được.";
            var from = data.FromLinux ? " (tệp của bản Linux)" : "";
            var changed = changes.Count > 0;
            var done = changed ? $"Đã khôi phục từ “{name}”{from}: {Backup.Summary(data)}.{skipped}" : $"Cài đặt không phải đổi: đã giống “{name}”.{skipped}";
            var applied = !changed || Tsf.NotifySettingsChanged();
            // Undo works from here on, while the learned words wait too.
            if (changed) MainWindow.ShowRestored(done + (applied ? "" : MainWindow.Reopen), changes);
            if (!add)
            {
                if (!changed) MainWindow.ShowNote(done);
                return;
            }
            // Only once the settings are in.
            var result = await Wait(RestoreButton, () => Learned.TakeIn(data.Learned));
            var took = result == Learned.Result.Done;
            if (took) applied &= Tsf.NotifySettingsChanged();
            var taken = took ? "Đã thêm chữ đã học" : $"Chưa thêm được chữ đã học: {Why(result)}";
            var reopen = applied ? "" : MainWindow.Reopen;
            if (!changed) MainWindow.ShowNote($"{done} {taken}.{reopen}");
            else if (MainWindow.IsRestored(changes)) MainWindow.ShowRestored($"{done} {taken}{(took ? "; Hoàn tác không gỡ phần này" : "")}.{reopen}", changes);
            // Undone, or something else saved meanwhile: its Undo stays.
            else MainWindow.ShowError($"{taken}.{reopen}");
        }
    }
}
