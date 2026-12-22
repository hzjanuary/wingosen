using System.Collections.Generic;
using System.Linq;

namespace NgoSen.Settings
{
    /// One thing the installer set up, as it stands now.
    sealed class Check
    {
        public string Title;
        public bool Ok;
        // One line on what the user sees, right or wrong.
        public string Detail;
        // The same for the copied report, in English.
        public string Report;
        // Whether running the installer again fixes it; otherwise Detail says what to do.
        public bool InstallerFixes = true;
        // Keyboards the row's button takes off the list; none, no button.
        public List<string> Removable = new List<string>();
        // Ngó Sen is off the keyboard list, and the row's button puts it back.
        public bool Addable;
        // Windows needs a sign-in, or a restart, before the rest counts.
        public bool NeedsSignIn;

        /// Shown only while it is needed. Until the sign-in Windows keeps its own
        /// Vietnamese layout loaded, whose number row types letters.
        public static Check SignIn() => new Check
        {
            Title = "Khởi động lại máy một lần để gõ được phím số",
            Detail = "Windows vừa thêm tiếng Việt. Đến khi bạn khởi động lại (hoặc đăng xuất rồi đăng nhập), hàng phím số còn ra chữ ă, â, ê, ô.",
            Report = "Vietnamese just added: sign-in still needed",
            InstallerFixes = false,
            NeedsSignIn = true,
        };

        /// Other Vietnamese typing programs running, by file name without ".exe".
        /// It asks to quit them, not to switch them to English: OpenKey keeps
        /// that choice per app by default, so it would go on in the others.
        public static Check OtherApps(IReadOnlyCollection<string> running)
        {
            if (running.Count == 0)
                return new Check
                {
                    Title = "Không có bộ gõ khác ghi đè phím",
                    Ok = true,
                    Detail = "Không thấy UniKey, EVKey, OpenKey hay GoTiengViet đang chạy.",
                    Report = "no other Vietnamese typing app",
                    InstallerFixes = false,
                };
            // The name people know: UniKeyNT and OpenKey64 are file names.
            var names = string.Join(", ", running.Select(n => n.Replace("NT", "").Replace("64", "").Replace("32", "")).Distinct());
            return new Check
            {
                Title = $"Có bộ gõ khác đang ghi đè phím: {names}",
                Detail = $"{names} đang chạy nền và cùng sửa chữ với Ngó Sen, nên chữ có thể bị mất, bị lặp hoặc sai dấu. "
                    + $"Cách tắt: bấm chuột phải vào biểu tượng {names} cạnh đồng hồ rồi chọn thoát. "
                    + $"Nhớ tắt cả mục khởi động cùng Windows trong {names}, không thì mở máy lại bị tiếp.",
                Report = "running: " + string.Join(", ", running.Select(n => n + ".exe")),
                InstallerFixes = false,
            };
        }

        /// The line above the rows and the one under it, saying what to do.
        public static (string Title, string Help) Summary(IReadOnlyCollection<Check> checks)
        {
            var failed = checks.Where(c => !c.Ok).ToList();
            if (failed.Count == 0) return ("Mọi thứ đã sẵn sàng", "Bộ cài đã làm đủ các việc dưới đây.");
            if (failed.All(c => c.NeedsSignIn)) return ("Cần khởi động lại máy", "Ngó Sen đã cài xong, chỉ còn bước này.");
            var byInstaller = failed.Count(c => c.InstallerFixes);
            var help = byInstaller == failed.Count
                ? "Chạy lại bộ cài Ngó Sen (install.cmd) để sửa, rồi bấm Kiểm tra lại."
                : failed.Count == 1 && failed[0].Removable.Count > 0
                ? "Bấm Gỡ giúp tôi ở dòng bị lỗi."
                : failed.Count == 1 && failed[0].Addable
                ? "Bấm Thêm lại ở dòng bị lỗi."
                : byInstaller == 0
                ? "Làm theo hướng dẫn ở dòng bị lỗi, rồi bấm Kiểm tra lại."
                : "Làm theo hướng dẫn ở dòng có hướng dẫn riêng, chạy lại bộ cài Ngó Sen (install.cmd) cho các dòng còn lại, rồi bấm Kiểm tra lại.";
            return ($"Có {failed.Count} việc cần sửa", help);
        }
    }
}
