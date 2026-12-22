using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using NgoSen.Settings;

static class MacroFileTests
{
    static int failed;

    static void Check(bool ok, string what)
    {
        if (ok) return;
        failed++;
        Console.WriteLine("FAIL: " + what);
    }

    static List<MacroPair> Parse(string text, List<int> skipped = null) => MacroFile.Parse(text, skipped ?? new List<int>());

    static string Pairs(IEnumerable<MacroPair> pairs) => string.Join("|", pairs.Select(p => p.Key + "=" + p.Text));

    static byte[] Bytes(byte[] bom, Encoding encoding, string text) => bom.Concat(encoding.GetBytes(text)).ToArray();

    static int Main()
    {
        // Keys saved, against the totals of the Linux settings' tests.
        int Saved(string w, string brackets, string finals, string onsets) => KeySavings.Percent(name =>
            name == "W2U" ? w : name == "BracketTransform" ? brackets : name == "ShortFinals" ? finals : name == "ShortOnsets" ? onsets : null);
        Check(Saved("disabled", "disabled", "0", "0") == 0 && Saved("disabled", "disabled", "1", "0") == 3 && Saved("disabled", "disabled", "0", "1") == 3, "keys saved alone");
        Check(Saved("non-start", "disabled", "1", "0") == 4 && Saved("non-start", "disabled", "1", "1") == 6, "keys saved with w");
        Check(Saved("non-start", "everywhere", "0", "0") == 2 && Saved("disabled", "non-start", "1", "1") == 8, "keys saved with brackets");
        Check(new[] { "Telex", "VNI", "Telex + VNI", "VIQR", "Microsoft layout" }.Where(KeySavings.HasShortTyping).SequenceEqual(new[] { "Telex", "VNI" }), "short typing methods");

        // Keys.
        foreach (var key in new[] { "vn", "đc", ">=", "+-", "g.h", "c/o", "(c)", "a>b", "@gm", "G.H", "1/2" })
            Check(MacroRules.ValidKey(key), "valid key " + key);
        foreach (var key in new[] { "", "v n", "a:b", "≥", "a\tb", "#todo", ";;", "đ.t", "h2o", "g.h " })
            Check(!MacroRules.ValidKey(key), "invalid key " + key);

        // Encodings: UTF-16 by its byte order mark, UTF-8 with or without one.
        var unikey = MacroFile.Header + "\r\nhn:Hà Nội\r\n";
        Check(MacroFile.Decode(Bytes(new byte[] { 0xFF, 0xFE }, new UnicodeEncoding(false, false), unikey)) == unikey, "UTF-16 LE");
        Check(MacroFile.Decode(Bytes(new byte[] { 0xFE, 0xFF }, new UnicodeEncoding(true, false), unikey)) == unikey, "UTF-16 BE");
        Check(MacroFile.Decode(Bytes(new byte[] { 0xEF, 0xBB, 0xBF }, new UTF8Encoding(false), unikey)) == unikey, "UTF-8 with BOM");
        Check(MacroFile.Decode(new UTF8Encoding(false).GetBytes(unikey)) == unikey, "UTF-8");
        // TCVN3 "Hµ Néi" bytes are not UTF-8.
        Check(MacroFile.Decode(new byte[] { 0x68, 0x6E, 0x3A, 0x48, 0xB5, 0x20, 0x4E, 0xE9, 0x69 }) == null, "old encoding refused");
        Check(MacroFile.Decode(Bytes(new byte[0], new UnicodeEncoding(false, false), "hn:Hà Nội")) == null, "UTF-16 without BOM refused");

        // Lines: Unikey's header and comments are neither macros nor skipped.
        var skipped = new List<int>();
        var found = Parse(unikey + "; note\n# note\n\nbad line\nkg:\nđ.t:điện thoại\n>=:≥\ng.h:GitHub\n", skipped);
        Check(Pairs(found) == "hn=Hà Nội|>==≥|g.h=GitHub", "unikey lines: " + Pairs(found));
        Check(string.Join(",", skipped) == "6,7,8", "skipped lines: " + string.Join(",", skipped));

        // Only a line starting with ; is Unikey's header.
        Check(Pairs(Parse("warn\tDO NOT DELETE THIS LINE\n")) == "warn=DO NOT DELETE THIS LINE", "header text in a first row");
        // Many keys parse at once: the cap is the table's, not the file's.
        var many = string.Join("\n", Enumerable.Range(0, 40000).Select(i => "k" + Letters(i) + ":x"));
        Check(Parse(many).Count == 40000, "40000 keys");

        // A byte order mark inside, from files joined together.
        Check(Pairs(Parse("vn\tViệt Nam\n\uFEFFhn\tHà Nội\n")) == "vn=Việt Nam|hn=Hà Nội", "BOM mid file");
        // A key may hold ||.
        Check(Pairs(Parse("a||b:Example\n")) == "a||b=Example", "key with ||");

        // The first tab or colon ends the key: a key holds neither.
        Check(Pairs(Parse("url\thttps://a.vn\n")) == "url=https://a.vn", "tab file with a colon in the text");
        Check(Pairs(Parse("k:a b:c\n")) == "k=a b:c", "colon file with a colon in the text");
        // A tab in the text is a control character the input method refuses.
        skipped.Clear();
        Check(Parse("k:a\tb\n", skipped).Count == 0 && skipped.SequenceEqual(new[] { 1 }), "tab in the text");
        // Text stays as written; the key is trimmed.
        Check(Pairs(Parse(" vn :  Việt Nam \n")) == "vn=  Việt Nam ", "spaces: " + Pairs(Parse(" vn :  Việt Nam \n")));
        // Of two lines with one key, the later wins in the earlier's place.
        Check(Pairs(Parse("vn:a\nhn:b\nVN:c\n")) == "VN=c|hn=b", "same key twice");

        // Merging keeps the user's text and offers the file's.
        var own = new List<MacroPair> { new MacroPair("vn", "Việt Nam"), new MacroPair("hn", "Hà Nội") };
        var merged = MacroFile.Merge(own, Parse("VN:Viet Nam\nhn:Hà Nội\nsg:Sài Gòn\n"));
        Check(merged.Added == 1 && Pairs(merged.Entries) == "vn=Việt Nam|hn=Hà Nội|sg=Sài Gòn", "merge: " + Pairs(merged.Entries));
        Check(Pairs(merged.Differing) == "VN=Viet Nam", "differing: " + Pairs(merged.Differing));
        Check(Pairs(MacroFile.TakeFromFile(merged.Entries, merged.Differing)) == "vn=Viet Nam|hn=Hà Nội|sg=Sài Gòn", "take from file");

        // A full table adds nothing more and says how many were left.
        var full = Enumerable.Range(0, MacroRules.MaxEntries).Select(i => new MacroPair("k" + Letters(i), "x")).ToList();
        var over = MacroFile.Merge(full, Parse("vn:a\nhn:b\nk" + Letters(0) + ":y\n"));
        Check(over.Added == 0 && over.NoRoom == 2 && over.Differing.Count == 1, $"full table: {over.Added} {over.NoRoom} {over.Differing.Count}");

        var crowd = MacroFile.Merge(full, Parse(many));
        Check(crowd.NoRoom == 40000 - MacroRules.MaxEntries, "merge into a full table");

        // Saved and read again, a table comes back the same.
        var table = new List<MacroPair> { new MacroPair("vn", "Việt Nam"), new MacroPair("g.h", "GitHub"), new MacroPair("url", "https://a.vn"),
            new MacroPair(">=", "≥"), new MacroPair("sp", " hai  khoảng "), new MacroPair("emo", "😀") };
        var again = Parse(MacroFile.Decode(MacroFile.WriteTabs(table)));
        Check(Pairs(again) == Pairs(table), "round trip: " + Pairs(again));
        Check(Encoding.UTF8.GetString(MacroFile.Write(table)).StartsWith(MacroFile.Header + "\r\nvn:Việt Nam\r\n"), "Unikey layout");

        // A copy in tabs reads back whole; the Unikey file leaves out what Unikey would misread.
        Check(Pairs(Parse(MacroFile.Decode(MacroFile.Write(table)))) == Pairs(table.Where(p => p.Key != "emo")), "emoji row left out");
        var heavy = Enumerate(300, i => new MacroPair("k" + Letters(i), new string('a', 500)));
        Check(MacroFile.UnikeyRows(heavy).Count == 259, "512 KB: " + MacroFile.UnikeyRows(heavy).Count);
        Check(Pairs(Parse(MacroFile.Decode(MacroFile.WriteTabs(table)))) == Pairs(table), "tab copy round trip");
        // fcitx5-unikey writes its header without a semicolon.
        Check(Pairs(Parse("DO NOT DELETE THIS LINE*** version=1 ***\nhn:Hà Nội\n")) == "hn=Hà Nội", "header without ;");
        Check(MacroFile.Merge(own, Parse("g.h:GitHub\nvn:x\n")).AddedSymbols == 1, "added symbol keys");
        var longKey = new List<MacroPair> { new MacroPair(new string('a', 15), "short"), new MacroPair(new string('a', 16), "x"), new MacroPair("đđđđđđđđ", "y") };
        // Left out, a long key cannot shadow the short one it starts with.
        Check(Pairs(Parse(MacroFile.Decode(MacroFile.Write(longKey)))) == "aaaaaaaaaaaaaaa=short", "long keys left out");
        // Not written for Unikey: its overflow could read as another row.
        var overflow = new List<MacroPair> { new MacroPair("x", new string('ệ', 345) + "vn:oops"), new MacroPair("hn", "Hà Nội") };
        Check(Pairs(Parse(MacroFile.Decode(MacroFile.Write(overflow)))) == "hn=Hà Nội", "long row left out of the Unikey file");

        // Update check: the same reading as the tray (crates/ngosen-tray/src/update.rs).
        Check(UpdateInfo.Parse("1.0.1") == new Version(1, 0, 1), "version parsed");
        foreach (var bad in new[] { null, "", "1.0", "1.0.1.2", "v1.0.1", "1.0.1-rc1", " 1.0.1", "1.0.+1", "1.0.99999", "-1.0.1" })
            Check(UpdateInfo.Parse(bad) == null, "version refused " + bad);
        Check(UpdateInfo.Newer("1.0.10", "1.0.9") == new Version(1, 0, 10), "newer by numbers");
        Check(UpdateInfo.Newer("1.0.1", "1.0.1") == null, "same version not offered");
        Check(UpdateInfo.Newer("1.0.0", "1.0.1") == null, "older left from before an upgrade");
        Check(UpdateInfo.Newer("junk", "1.0.1") == null, "junk not offered");
        Check(UpdateInfo.Page(new Version(1, 0, 2)) == "https://github.com/ngosen/wingosen/releases/tag/v1.0.2", "release page");

        // Other Vietnamese keyboards: what the check page finds and what its button may take off.
        const string telex = "042A:{C2CB2CF0-AF47-413E-9780-8BC3A3C16068}{5FB02EC5-0A77-4684-B4FA-DEF8A2195628}";
        ExtraKeyboards Keyboards(params (string, string[])[] list) => new ExtraKeyboards(list);
        var us = ("en-US", new[] { "CachedLanguageName", "0409:00000409" });
        var clean = Keyboards(us, ("vi", new[] { "CachedLanguageName", ExtraKeyboards.NgoSen.ToLowerInvariant() }));
        Check(clean.Found.Count == 0 && clean.Removable.Count == 0, "only Ngó Sen");
        var both = Keyboards(us, ("vi", new[] { ExtraKeyboards.NgoSen, "042a:0000042a", telex }));
        Check(string.Join("|", both.Removable) == "042a:0000042a|" + telex, "removable: " + string.Join("|", both.Removable));
        Check(both.Detail(true).Contains("ă, â, ê, ô") && both.Detail(true).Contains("Vietnamese Telex của Windows") && !both.Detail(true).Contains("Time & language"), both.Detail(true));
        Check(both.Report() == "other Vietnamese keyboards: vi 042a:0000042a, vi " + telex, both.Report());
        // The last Vietnamese keyboard is never offered.
        var alone = Keyboards(us, ("vi", new[] { telex }));
        Check(alone.Found.Count == 1 && alone.Removable.Count == 0 && alone.Detail(false).Contains("Time & language"), "without Ngó Sen");
        Check(!alone.Detail(false).Contains("phím số"), "Telex types digits");
        // With no other language, the extra one may be how the user types English.
        var only = Keyboards(("vi", new[] { ExtraKeyboards.NgoSen, ExtraKeyboards.Plain }));
        Check(only.Found.Count == 1 && only.Removable.Count == 0, "no other language");
        // Uninstalling puts keyboards back under Vietnamese only, so one under English stays.
        var mixed = Keyboards(("en-US", new[] { "0409:0000042A" }), ("vi", new[] { ExtraKeyboards.NgoSen, telex }));
        Check(mixed.Found.Count == 2 && string.Join("|", mixed.Removable) == telex, "mixed languages");
        Check(ExtraKeyboards.ComesBack(new[] { telex, ExtraKeyboards.Plain }) && !ExtraKeyboards.ComesBack(new[] { ExtraKeyboards.Plain }), "comes back");

        // Words are found however they are written.
        foreach (var typed in new[] { "róe", "roé", "RÓE", " róe ", "ro\u0065\u0301", "é" })
            Check(WordSearch.Fold("roé").Contains(WordSearch.Fold(typed)), "finds roé by " + typed);
        Check(WordSearch.Fold("Tủy") == "tuỷ" && WordSearch.Fold("hoàn") == "hoàn", "tone placement");
        Check(!WordSearch.Fold("roé").Contains(WordSearch.Fold("roe")), "marks still count");
        Check(WordSearch.Fold("\uD83D") == "\uD83D", "half a pair");

        CheckTests.Run(Check);
        BackupTests.Run(Check, "../../settings/keys.tsv");
        LinuxBackupTests.Run(Check, "../../settings/keys.tsv", "../../crates/wingosen-typing/data/vietnamese.cm.dict");

        Console.WriteLine(failed == 0 ? "all passed" : $"{failed} failed");
        return failed == 0 ? 0 : 1;
    }

    static List<MacroPair> Enumerate(int n, Func<int, MacroPair> make) => Enumerable.Range(0, n).Select(make).ToList();

    static string Letters(int n)
    {
        var s = "";
        do { s += (char)('a' + n % 26); n /= 26; } while (n > 0);
        return s;
    }
}
