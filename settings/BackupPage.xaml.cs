using System;
using System.Collections.Generic;
using System.IO;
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
        }

        // Nothing on it shows a stored value.
        public void Reload() { }

        public void SetNarrow(bool narrow) => Pages.Fit(Body, narrow);

        void OnSave(object sender, RoutedEventArgs e)
        {
            var now = DateTime.Now;
            var dialog = new SaveFileDialog { Title = "Sao lưu ra tệp", FileName = Backup.FileName(now), Filter = Filter };
            if (dialog.ShowDialog(Window.GetWindow(this)) != true) return;
            byte[] bytes;
            // Read before the file is touched: a backup that cannot hold
            // everything is not made.
            try { bytes = Backup.Write(Backup.Take(Store.ForBackup, Store.Specs(), ChatShorthand.Keys), Machine.Version().Version, now); }
            catch (Exception ex) when (Backup.IsStoreError(ex))
            {
                MainWindow.ShowError("Chưa sao lưu: có phần cài đặt đang bận hoặc không đọc được. Thử lại sau.");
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
            MainWindow.ShowNote($"Đã sao lưu ra “{Path.GetFileName(dialog.FileName)}”.");
        }

        void OnRestore(object sender, RoutedEventArgs e)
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
                data = Backup.Read(File.ReadAllBytes(dialog.FileName), Store.Specs(), ChatShorthand.Keys);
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
            if (changes.Count == 0)
            {
                MainWindow.ShowNote($"Không có gì phải đổi: mọi thứ đã giống “{name}”.{skipped}");
                return;
            }
            var applied = Tsf.NotifySettingsChanged();
            MainWindow.ShowRestored($"Đã khôi phục từ “{name}”: {Backup.Summary(data)}.{skipped}{(applied ? "" : MainWindow.Reopen)}", changes);
        }
    }
}
