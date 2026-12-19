using System;
using System.Collections.Generic;
using System.Linq;

namespace NgoSen.Settings
{
    /// Vietnamese keyboards other than Ngó Sen in the user's language list.
    /// The rules are here without the registry, so that they can be tested.
    sealed class ExtraKeyboards
    {
        public const string NgoSen = "042A:{FEF335C1-45C7-4881-BD3F-EFF4DE739B68}{4C471A3C-972C-4DA5-AB01-CC2F39195DF6}";
        /// Windows' own Vietnamese layout: its number row types ă â ê ô, the tone marks and đ.
        public const string NumberRow = "042A:0000042A";
        /// The plain "Vietnamese - US keyboard", which Windows adds on its own.
        public const string Plain = "042A:00000409";
        const string Telex = "042A:{C2CB2CF0-AF47-413E-9780-8BC3A3C16068}{5FB02EC5-0A77-4684-B4FA-DEF8A2195628}";
        const string NumberKey = "042A:{C2CB2CF0-AF47-413E-9780-8BC3A3C16068}{591AE943-56BE-48F6-8966-06B43915CC5A}";

        /// Every one found, with its language: the Vietnamese layout can also
        /// sit under English.
        public readonly List<(string Language, string Tip)> Found = new List<(string, string)>();
        /// Those the button takes off: under Vietnamese, and only while Ngó Sen
        /// is there too and another language has a keyboard, or the user could
        /// be left with nothing to type Vietnamese, or English, with.
        public readonly List<string> Removable = new List<string>();

        public ExtraKeyboards(IEnumerable<(string Language, string[] Tips)> list)
        {
            var all = list.ToList();
            var english = all.Any(l => !Same(l.Language, "vi") && l.Tips.Any(t => t.Contains(":")));
            foreach (var (language, tips) in all)
            {
                var extra = tips.Where(t => IsVietnamese(t) && !Same(t, NgoSen)).ToList();
                Found.AddRange(extra.Select(t => (language, t)));
                if (english && Same(language, "vi") && tips.Any(t => Same(t, NgoSen)))
                    Removable.AddRange(extra.Where(t => t.StartsWith("042A:", StringComparison.OrdinalIgnoreCase)));
            }
        }

        static bool Same(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

        static bool IsVietnamese(string tip) =>
            tip.StartsWith("042A:", StringComparison.OrdinalIgnoreCase) || tip.EndsWith(":0000042A", StringComparison.OrdinalIgnoreCase);

        static string Name(string tip) =>
            tip.EndsWith(":0000042A", StringComparison.OrdinalIgnoreCase) ? "Vietnamese của Windows"
            : Same(tip, Plain) ? "Vietnamese - US của Windows"
            : Same(tip, Telex) ? "Vietnamese Telex của Windows"
            : Same(tip, NumberKey) ? "Vietnamese Number Key-Based của Windows"
            : "bàn phím tiếng Việt của bộ gõ khác";

        /// What the user sees on the row; with no button, where to remove them.
        public string Detail(bool button)
        {
            if (Found.Count == 0) return "Win+Space không chuyển nhầm sang bàn phím tiếng Việt nào khác.";
            var names = string.Join(", ", Found.Select(f => Name(f.Tip)).Distinct());
            var digits = Found.Any(f => f.Tip.EndsWith(":0000042A", StringComparison.OrdinalIgnoreCase))
                ? " Bàn phím Vietnamese của Windows gõ phím số ra chữ ă, â, ê, ô."
                : "";
            return $"Danh sách bàn phím còn có: {names}. Win+Space có thể chuyển nhầm sang đó.{digits}"
                + (button ? "" : " Gỡ trong Cài đặt của Windows, phần Ngôn ngữ (Time & language).");
        }

        public string Report() => Found.Count == 0
            ? "no other Vietnamese keyboard"
            : "other Vietnamese keyboards: " + string.Join(", ", Found.Select(f => $"{f.Language} {f.Tip}"));

        /// Whether uninstalling Ngó Sen brings any of these back: the plain one is not kept.
        public static bool ComesBack(IEnumerable<string> removed) => removed.Any(t => !Same(t, Plain));
    }
}
