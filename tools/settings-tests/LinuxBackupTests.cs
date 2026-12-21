using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json.Nodes;
using NgoSen.Settings;

/// Files of the Linux editions. Those in samples/ were written by the
/// released packages, running in a container.
static class LinuxBackupTests
{
    public static void Run(Action<bool, string> check, string keysPath, string dictPath)
    {
        List<KeySpec> specs;
        using (var r = new StreamReader(keysPath)) specs = KeySpec.Parse(r);
        var bundled = File.ReadAllLines(dictPath);
        check(bundled.Length > 8000 && bundled.All(w => WordRules.DictionaryWord(w) == w), "the bundled dictionary: " + bundled.Length);

        BackupData ReadText(string t) => Backup.Read(Encoding.UTF8.GetBytes(t), specs, BackupTests.abbreviations, () => bundled);
        List<BackupChange> Restore(BackupTests.FakeStore s, BackupData d) => Backup.Restore(s, d, specs, BackupTests.abbreviations);
        string Refused(string t)
        {
            try { ReadText(t); return null; }
            catch (BackupFileException e) { return e.Message; }
        }
        BackupData Config(string inside) => ReadText("{\"config\":{" + inside + "}}");
        BackupTests.FakeStore Mine() => new BackupTests.FakeStore
        {
            Values = { ["InputMethod"] = "VIQR", ["Log"] = 2, ["KeepAfter"] = 3, ["ChatShorthand"] = 0, ["CapitalizeStartOfText"] = 1,
                ["Table"] = new[] { "cty\tcông ty" }, ["DictionaryWords"] = new[] { "khum", "zalo" } },
            Kept = { "ko" },
        };

        // fcitx5, with settings, macros and words changed.
        var text = File.ReadAllText("samples/linux-fcitx5-1.19.0.json");
        var data = ReadText(text);
        var expected = new Dictionary<string, string>
        {
            ["InputMethod"] = "VNI", ["ModernStyle"] = "0", ["W2U"] = "everywhere", ["BracketTransform"] = "non-start", ["ShortFinals"] = null, ["ShortOnsets"] = null, ["RawWordAfterSlash"] = null,
            ["AutoNonVnRestore"] = null, ["OutputCharset"] = "VNI Windows", ["EnableDictionary"] = "1", ["DoubleSpaceToPeriod"] = "1",
            ["DoubleHyphenToEmDash"] = null, ["AutoCapitalizeAfterPunctuation"] = "1", ["LockWordKey"] = "shift", ["TrayIcon"] = "letters",
            ["Macros"] = "0", ["CapitalizeMacros"] = null, ["ChatShorthand"] = "1", ["GuessDiacritics"] = "1", ["FixTypos"] = "1",
            ["LearnDiacritics"] = null, ["ConvertFrom"] = "VIQR", ["ConvertTo"] = null, ["ConvertCase"] = "4", ["ConvertStripDiacritics"] = null,
            ["ConvertHotkey"] = "ctrl+shift+f9",
        };
        foreach (var s in specs.Where(s => s.Name != "Log" && s.Name != "UpdateCheck" && s.Name != "KeepAfter"))
            check(data.Settings.TryGetValue(s.Name, out var v) && expected.TryGetValue(s.Name, out var e) && v == e, "fcitx5 " + s.Name + ": " + v);
        check(data.Settings.Count == expected.Count, "fcitx5 settings: " + data.Settings.Count);
        check(string.Join("|", data.Macros.Select(m => m.Key + "=" + m.Text)) == "vn=Việt Nam|hn=Hôm nay $DATE|>==≥", "fcitx5 macros");
        check(string.Join(" ", data.Words) == "gemini tbong zalo", "fcitx5 words: " + string.Join(" ", data.Words.Take(9)));
        check(data.Learned == "timsen-personal 1\n1\t4\tgemini\n1\t3\tzalopay\n2\t2\tgemini\tzalopay\n", "fcitx5 learned words");
        // tk1 and the phrase "Ngó Sen".
        check(data.Skipped == 2, "fcitx5 skipped: " + data.Skipped);

        var there = Mine();
        var changes = Restore(there, data);
        check(string.Join(" ", (string[])there.Values["DictionaryWords"]) == "gemini khum tbong zalo" && data.Added == 2, "words join the ones here");
        check(((string[])there.Values["Table"]).Length == 3 && there.Kept.SetEquals(new[] { "ko" }), "macros replaced, abbreviations left");
        check(there.Values["KeepAfter"] is int and 3 && there.Values["Log"] is int and 2 && there.Values["ChatShorthand"] is int and 1, "on there, so on here; what Linux has not stays");
        check(there.Values["AutoCapitalizeAfterPunctuation"] is int and 1 && !there.Values.ContainsKey("CapitalizeStartOfText"), "capitals");
        check(Backup.Summary(data) == "26 cài đặt, 3 gõ tắt, thêm 2 chữ của tôi", Backup.Summary(data));
        check(Backup.Undo(there, changes) == 0 && there.Text() == Mine().Text(), "undone: " + there.Text());

        data = Config("\"ShortFinals\":\"True\",\"ShortOnsets\":\"False\",\"ToneEndsWord\":\"True\"");
        check(data.Settings.Count == 2 && data.Settings["ShortFinals"] == "1" && data.Settings["ShortOnsets"] == null, "short typing");

        // The chat abbreviations turned off there, as a Windows file keeps them.
        BackupData Kept(string list)
        {
            try { return ReadText("{\"kept_shorthand\":" + list + "}"); }
            catch (BackupFileException) { return null; }
        }
        data = Kept("[\"dc\",\"KO\",\"zzq\"]");
        check(data?.Kept != null && data.Kept.SequenceEqual(new[] { "dc", "ko" }) && data.Skipped == 1, "kept abbreviations: " + (data?.Kept == null ? "none" : string.Join(",", data.Kept)));
        if (data?.Kept != null)
        {
            there = Mine();
            changes = Restore(there, data);
            check(there.Kept.SetEquals(new[] { "dc", "ko" }), "kept abbreviations restored: " + string.Join(",", there.Kept));
            check(Backup.Undo(there, changes) == 0 && there.Kept.SetEquals(new[] { "ko" }), "kept abbreviations undone");
        }
        data = Kept("[]");
        check(data?.Kept != null && data.Kept.Count == 0, "none kept there expands all here");
        check(Kept("[\"zzq\"]") == null, "only unknown ones: nothing to restore");
        check(Refused("{\"kept_shorthand\":\"ko\"}") == Backup.Damaged, "kept abbreviations not a list");

        // IBus always writes the whole dictionary; here nothing was changed. Its
        // defaults had chat abbreviations and typo fixing on, which are off here.
        data = ReadText(File.ReadAllText("samples/linux-ibus-1.10.1.json"));
        check(data.Words == null && data.Macros == null && data.Learned == null && data.Skipped == 0, "IBus as installed: " + data.Skipped);
        check(data.Settings.Count == 23 && data.Settings.Where(s => s.Value != null).Select(s => s.Key).SequenceEqual(new[] { "AutoCapitalizeAfterPunctuation", "ChatShorthand", "FixTypos" }), "IBus settings: " + string.Join(",", data.Settings.Where(s => s.Value != null).Select(s => s.Key + "=" + s.Value)));
        there = Mine();
        Restore(there, data);
        check(((string[])there.Values["DictionaryWords"]).Length == 2 && ((string[])there.Values["Table"]).Length == 1, "IBus leaves the lists here");
        check(Backup.Summary(data) == "23 cài đặt", Backup.Summary(data));

        // Dictionaries of other versions.
        string Words(IEnumerable<string> words) => new JsonObject { ["dictionary"] = string.Join("\n", words) + "\n" }.ToJsonString();
        check(Refused(Words(bundled.Skip(500).Concat(new[] { "biêt", "viêc", "môt" }))).Contains("không có gì"), "old misspellings are not added words");
        data = ReadText(Words(bundled.Concat(new[] { "khoẳm", "#x", "Tbong", "a1" })));
        check(string.Join(" ", data.Words) == "khoẳm tbong" && data.Skipped == 2, "words of a newer dictionary: " + string.Join(" ", data.Words));
        there = Mine();
        Restore(there, data);
        check(string.Join(" ", (string[])there.Values["DictionaryWords"]) == "khoẳm khum tbong zalo", "and the ones here stay");
        check(Refused("{\"dictionary\":\"\"}").Contains("không có gì") && Config("\"W2U\":\"Disabled\"").Words == null, "no dictionary");
        check(string.Join(" ", ReadText("{\"dictionary\":\"khoẳm\",\"dictionary_added\":[\"tbong\",\"khoai\",\"biêt\"]}").Words) == "tbong", "added words listed apart, from an old dictionary too");
        check(ReadText("{\"config\":{\"W2U\":\"Disabled\"},\"dictionary_added\":[]}").Words == null, "none added");
        var full = Mine();
        full.Values["DictionaryWords"] = Enumerable.Range(0, WordRules.MaxDictionaryWords - 1).Select(Letters).ToArray();
        data = ReadText("{\"dictionary_added\":[\"tbong\",\"tbonga\"]}");
        Restore(full, data);
        check(((string[])full.Values["DictionaryWords"]).Length == WordRules.MaxDictionaryWords && data.Added == 1 && data.Skipped == 1, "a full list");
        check(Restore(there, ReadText("{\"dictionary_added\":[\"tbong\"]}")).Count == 0, "nothing new to add");

        // Settings on their own.
        data = Config("\"InputMethod\":\"Custom\",\"OutputCharset\":\"VIQR\",\"LockWordModifier\":\"Alt\",\"TrayIconKind\":\"vi / en\",\"ConvertCase\":\"0\",\"EmojiSuggestions\":\"True\",\"ModernStyle\":\"maybe\",\"EnableMacro\":false,\"ChatShorthand\":\"1\"");
        check(data.Skipped == 6 && data.Settings.Count == 2 && data.Settings["Macros"] == "0" && data.Settings["ChatShorthand"] == "1", "unknown values: " + data.Skipped);
        check(Config("\"W2U\":\"Non-Start\",\"LockWordModifier\":\"Disabled\"").Settings["LockWordKey"] == "off", "off is called Disabled");
        foreach (var (key, want) in new[] { ("{}", null), ("\"\"", null), ("{\"0\":\"Control+Alt+F9\"}", "ctrl+alt+f9"), ("\"Control+Shift+F9\"", "ctrl+shift+f9") })
            check(Config("\"ConvertKey\":" + key) is var d && d.Skipped == 0 && d.Settings["ConvertHotkey"] == want, "convert key " + key);
        foreach (var key in new[] { "{\"0\":\"Control+Shift+F6\"}", "{\"0\":\"Control+Shift+F9\",\"1\":\"Control+Alt+F9\"}", "{\"0\":{}}" })
            check(Config("\"W2U\":\"Disabled\",\"ConvertKey\":" + key) is var d && d.Skipped == 1 && !d.Settings.ContainsKey("ConvertHotkey"), "convert key " + key);
        data = Config("\"GuessDiacritics\":\"False\",\"CapitalizeStartOfText\":\"True\",\"AutoCapitalizeAfterPunctuation\":\"False\"");
        check(data.Settings["FixTypos"] == null && data.Settings["GuessDiacritics"] == null && data.Settings["AutoCapitalizeAfterPunctuation"] == "1", "an older file");
        check(Config("\"GuessDiacritics\":\"True\",\"FixTypos\":\"False\"").Settings["GuessDiacritics"] == "1", "a newer one");

        check(Config("\"KeepAfter\":\"Three times\"").Settings["KeepAfter"] == "3" && Config("\"KeepAfter\":\"Two times\"").Settings["KeepAfter"] == null
            && Config("\"KeepAfter\":\"Never\"").Settings["KeepAfter"] == "3", "how many times to put back");
        check(Config("\"MacroSkipTriggerModifier\":\"Shift\"").Settings["LockWordKey"] == "shift" && !Config("\"MacroSkipTriggerModifier\":\"Disabled\",\"W2U\":\"Disabled\"").Settings.ContainsKey("LockWordKey")
            && Config("\"MacroSkipTriggerModifier\":\"Shift\",\"LockWordModifier\":\"Ctrl\"").Settings["LockWordKey"] == null, "the lock key under its old name");
        string Own(string config, string words) => "{\"config\":{" + config + "},\"dictionary_added\":[\"khoẳm\"],\"learned\":{\"my_words\":\"ngosen-my-words 1\\n" + words + "\"}}";
        check(ReadText(Own("\"EnableDictionary\":\"False\"", "tbong\\n")).Settings["EnableDictionary"] == "1" && ReadText(Own("", "tbong\\n")).Settings["EnableDictionary"] == "1"
            && ReadText(Own("\"EnableDictionary\":\"False\"", "khoai\\n")).Settings["EnableDictionary"] == "1", "words that were in use stay so");
        check(ReadText(Own("\"EnableDictionary\":\"False\"", "Ngó Sen\\n")).Settings["EnableDictionary"] == null && ReadText(Own("", "")).Settings == null, "the dictionary stays off without them");

        // Lists with nothing to use leave the ones here.
        data = ReadText("{\"config\":{\"W2U\":\"Disabled\"},\"macros\":[{\"Key\":\"tk1\",\"Value\":\"x\"}],\"learned\":{\"dictionary\":\"\",\"my_words\":\"ngosen-my-words 1\\n\"}}");
        check(data.Macros == null && data.Words == null && data.Learned == null && data.Skipped == 1, "nothing usable");
        check(ReadText("{\"config\":{},\"macros\":[],\"dictionary_added\":[\"tbong\"]}").Macros == null, "empty macros");

        // Both parts: Windows' own. Files that are not a backup, or damaged.
        check(!ReadText("{\"meta\":{\"version\":1},\"config\":{\"W2U\":\"Disabled\"},\"windows\":{\"settings\":{}}}").FromLinux, "Windows first");
        check(Refused("{\"meta\":{\"version\":1,\"kind\":\"ngosen-learned\"},\"learned\":{\"dictionary\":\"timsen-personal 1\\n\"}}").Contains("không phải"), "a file of learned words");
        check(Refused("{\"meta\":{\"version\":2},\"config\":{\"W2U\":\"Disabled\"}}").Contains("mới hơn"), "a newer file");
        foreach (var version in new[] { "\"2.0\"", "2.5", "0", "\"x\"", "null", "{}" })
            check(Refused("{\"meta\":{\"version\":" + version + "},\"config\":{\"W2U\":\"Disabled\"}}")?.Contains("hỏng") == true, "version " + version);
        check(ReadText("{\"meta\":{},\"config\":{\"W2U\":\"Disabled\"}}").Settings.Count == 1, "no version");
        check(Refused("{\"rules\":[]}").Contains("Linux"), "only what Windows has not");
        foreach (var bad in new[] { "\"config\":[]", "\"macros\":{}", "\"macros\":[1]", "\"macros\":[{\"Key\":\"a\"}]", "\"dictionary\":[\"a\"]", "\"dictionary_added\":\"a\"",
            "\"dictionary_added\":[{}]", "\"learned\":\"timsen-personal 1\\n\"", "\"learned\":{\"dictionary\":\"hello\"}", "\"learned\":{\"my_words\":\"hello\"}", "\"meta\":1,\"config\":{}" })
            check(Refused("{" + bad + "}")?.Contains("hỏng") == true, "damaged: " + bad);

        static string Letters(int n) => "z" + string.Concat(Enumerable.Range(0, 4).Select(i => (char)('a' + n / (int)Math.Pow(26, i) % 26)));
    }
}
