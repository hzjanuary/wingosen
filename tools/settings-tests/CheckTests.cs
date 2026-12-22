using System;
using System.Collections.Generic;
using NgoSen.Settings;

/// The check page's summary for what is wrong on the machine.
static class CheckTests
{
    public static void Run(Action<bool, string> check)
    {
        var good = new Check { Ok = true };
        var installer = new Check();
        var byHand = new Check { InstallerFixes = false };
        var keyboard = new Check { InstallerFixes = false, Removable = new List<string> { ExtraKeyboards.Plain } };

        void Says(string title, string help, string what, params Check[] checks)
        {
            var (t, h) = Check.Summary(checks);
            check(t == title && h.Contains(help), $"check summary, {what}: {t} / {h}");
        }

        Says("Mọi thứ đã sẵn sàng", "đã làm đủ", "all good", good, good);
        Says("Cần khởi động lại máy", "chỉ còn bước này", "sign-in only", Check.SignIn(), good);
        Says("Có 1 việc cần sửa", "Chạy lại bộ cài", "installer", good, installer);
        Says("Có 1 việc cần sửa", "Gỡ giúp tôi", "keyboard", good, keyboard);
        Says("Có 1 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", "by hand", good, byHand);
        var missing = new Check { InstallerFixes = false, Addable = true };
        Says("Có 1 việc cần sửa", "Bấm Thêm lại", "off the list", good, missing);
        Says("Có 2 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", "off the list and by hand", missing, byHand);
        // Installing again does not replace the sign-in.
        Says("Có 2 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", "sign-in and keyboard", Check.SignIn(), keyboard);
        Says("Có 2 việc cần sửa", "cho các dòng còn lại", "sign-in and installer", Check.SignIn(), installer);
        check(!Check.SignIn().Ok, "a needed sign-in is not ok");

        var apps = Check.OtherApps(new[] { "OpenKey64", "UniKeyNT", "UniKey" });
        check(!apps.Ok && apps.Title == "Có bộ gõ khác đang ghi đè phím: OpenKey, UniKey", $"other apps, title: {apps.Title}");
        check(apps.Report == "running: OpenKey64.exe, UniKeyNT.exe, UniKey.exe", $"other apps, report: {apps.Report}");
        Says("Có 1 việc cần sửa", "Làm theo hướng dẫn ở dòng bị lỗi", "other app", good, apps);
        check(Check.OtherApps(new string[0]).Ok, "no other app is ok");
    }
}
