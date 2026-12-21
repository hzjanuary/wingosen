using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using NgoSen.Settings;

/// Backing up and restoring, against settings kept in memory.
static class BackupTests
{
    internal sealed class FakeStore : IBackupStore
    {
        // As install leaves an account: these two written out (Backup.SpelledOut).
        public Dictionary<string, object> Values = new Dictionary<string, object> { ["ChatShorthand"] = 0, ["FixTypos"] = 0 };
        public HashSet<string> Kept = new HashSet<string>();
        public string Unreadable;
        public bool KeptUnreadable;
        // The writes left before one fails; that one only, unless Stuck.
        public int FailAt = -1;
        public bool Stuck;
        public bool KeptStuck;
        // Refuses a write after it spoiled the file.
        public bool KeptGarbles;
        public int Writes;
        // An account install marked (settings version 1); not one of Values.
        public bool Unmarked;

        public object Read(string name)
        {
            if (name == Unreadable) throw new IOException("busy");
            if (name == "SettingsVersion") return Unmarked ? null : (object)1;
            return Values.TryGetValue(name, out var v) ? v : null;
        }

        void Count()
        {
            if (FailAt >= 0 && (Writes == FailAt || Stuck && Writes > FailAt))
            {
                Writes++;
                throw new UnauthorizedAccessException("refused");
            }
            Writes++;
        }

        // A value that takes one write only.
        public string RefuseBack;

        public void Write(string name, object value)
        {
            if (name == RefuseBack && Writes > FailAt) throw new IOException("refused");
            Count();
            if (value == null) Values.Remove(name);
            else Values[name] = value;
        }

        public HashSet<string> ReadKept()
        {
            if (KeptUnreadable) throw new IOException("busy");
            return new HashSet<string>(Kept);
        }

        public void WriteKept(string key, bool kept)
        {
            if (KeptStuck) throw new IOException("read-only");
            if (KeptGarbles)
            {
                Kept.Clear();
                throw new IOException("cut short");
            }
            Count();
            if (kept) Kept.Add(key);
            else Kept.Remove(key);
        }

        public string Text() => string.Join("\n", Values.OrderBy(v => v.Key, StringComparer.Ordinal)
            .Select(v => v.Key + "=" + (v.Value is string[] a ? "[" + string.Join("|", a) + "]" : v.Value.GetType().Name + " " + v.Value)))
            + "\nkept " + string.Join(",", Kept.OrderBy(k => k, StringComparer.Ordinal));

        public FakeStore Copy() => new FakeStore { Values = new Dictionary<string, object>(Values), Kept = new HashSet<string>(Kept) };
    }

    static readonly DateTime now = new DateTime(2026, 12, 20, 9, 5, 7);
    internal static readonly string[] abbreviations = { "ko", "dc", "K", "đh" };

    static FakeStore Mine() => new FakeStore
    {
        Values =
        {
            ["InputMethod"] = "VNI", ["ModernStyle"] = 0, ["AutoCapitalizeAfterPunctuation"] = 1, ["Log"] = 2,
            ["Table"] = new[] { "vn\tViệt Nam", "g.h\tGitHub \"/\\\" 😀", ">=\t≥" },
            ["DictionaryWords"] = new[] { "khoai", "đắk" },
        },
        Kept = { "ko", "đh" },
    };

    // An account no install has marked: the two switches unset.
    static FakeStore Unmarked()
    {
        var s = new FakeStore { Unmarked = true };
        s.Values.Clear();
        return s;
    }

    static FakeStore Other() => new FakeStore
    {
        Values =
        {
            ["InputMethod"] = "telex + vni", ["FixTypos"] = 0, ["GuessDiacritics"] = 1, ["CapitalizeStartOfText"] = 1, ["Log"] = 1,
            ["Table"] = new[] { "hn\tHà Nội" }, ["Elsewhere"] = "mine",
        },
        Kept = { "dc", "old" },
    };

    public static void Run(Action<bool, string> check, string keysPath)
    {
        List<KeySpec> specs;
        using (var r = new StreamReader(keysPath)) specs = KeySpec.Parse(r);
        check(specs.Count > 20, "keys.tsv read: " + specs.Count);

        BackupData Take(FakeStore s) => Backup.Take(s, specs, abbreviations);
        byte[] File(FakeStore s) => Backup.Write(Take(s), "1.2.0", now);
        BackupData Read(byte[] b) => Backup.Read(b, specs, abbreviations, () => new string[0]);
        BackupData ReadText(string t) => Read(Encoding.UTF8.GetBytes(t));
        List<BackupChange> Restore(FakeStore s, BackupData d) => Backup.Restore(s, d, specs, abbreviations);
        string Refused(string text)
        {
            try { ReadText(text); return null; }
            catch (BackupFileException e) { return e.Message; }
        }

        // There and back, on a machine with other settings.
        var file = File(Mine());
        var text = Encoding.UTF8.GetString(file);
        var there = Other();
        var changes = Restore(there, Read(file));
        check(there.Values["InputMethod"] as string == "VNI" && there.Values["ModernStyle"] is int and 0, "settings restored");
        check(!there.Values.ContainsKey("GuessDiacritics"), "a setting never changed goes back to never changed");
        // Written out all the same: a reader that knows only the earlier default takes a missing one as on.
        check(text.Contains("\"FixTypos\": \"0\"") && text.Contains("\"ChatShorthand\": \"0\""), "the file says they are off");
        // An account no install has marked still has them on.
        var unmarked = Encoding.UTF8.GetString(File(Unmarked()));
        check(unmarked.Contains("\"FixTypos\": \"1\"") && unmarked.Contains("\"ChatShorthand\": \"1\""), "an unmarked account says they are on");
        var oddStore = Unmarked(); oddStore.Values["FixTypos"] = 2;
        var odd = Encoding.UTF8.GetString(File(oddStore));
        check(odd.Contains("\"FixTypos\": \"0\"") && odd.Contains("\"ChatShorthand\": \"1\""), "a value it does not offer is off there");
        // Off from a file stays off in an unmarked account, where unset is on.
        var into = Unmarked();
        Restore(into, Read(file));
        check(into.Values.TryGetValue("FixTypos", out var fixOff) && fixOff is int and 0 && into.Values.TryGetValue("ChatShorthand", out var chatOff) && chatOff is int and 0, "off restored as off where unset is on");
        check(there.Values["Log"] is int and 1 && !text.Contains("\"Log\""), "the log level stays this machine's");
        check((there.Values["Table"] as string[]).SequenceEqual((string[])Mine().Values["Table"]), "macros replaced, text as written");
        check((there.Values["DictionaryWords"] as string[]).SequenceEqual(new[] { "khoai", "đắk" }), "words restored");
        check(there.Kept.SetEquals(new[] { "ko", "đh", "old" }), "abbreviations: " + string.Join(",", there.Kept));
        check(there.Values["Elsewhere"] as string == "mine", "other values left alone");
        check(Encoding.UTF8.GetString(File(there)) == text, "backed up again it is the same file");
        check(Restore(there, Read(file)).Count == 0, "restoring again changes nothing");
        check(Read(file).Skipped == 0, "nothing skipped in our own file");

        // Undo puts back the very same values.
        check(Backup.Undo(there, changes) == 0 && there.Text() == Other().Text(), "undone: " + there.Text());

        // Every setting makes the trip.
        foreach (var spec in specs.Where(s => s.Name != "Log"))
            foreach (var value in spec.Values)
            {
                var one = new FakeStore { Values = { [spec.Name] = spec.Dword ? int.Parse(value) : (object)value } };
                var to = new FakeStore();
                Restore(to, Read(File(one)));
                check(to.Text() == one.Text(), $"{spec.Name} = {value}: {to.Text()}");
            }

        // Something changed since the restore stays; the rest goes back.
        there = Other();
        changes = Restore(there, Read(file));
        there.Values["InputMethod"] = "VIQR";
        there.Kept.Remove("ko");
        check(Backup.Undo(there, changes) == 2, "what changed since stays");
        check(there.Values["InputMethod"] as string == "VIQR" && there.Values["FixTypos"] is int and 0 && there.Kept.SetEquals(new[] { "dc", "old" }) && !there.Kept.Contains("đh"), "the others went back");

        // The older capital switch counts as the one switch, both ways.
        var old = new FakeStore { Values = { ["CapitalizeStartOfText"] = 1 } };
        check(Take(old).Settings["AutoCapitalizeAfterPunctuation"] == "1", "old capital switch saved as the one");
        foreach (var value in new[] { "0", "1", null })
        {
            var s = old.Copy();
            var done = Restore(s, new BackupData { Settings = new Dictionary<string, string> { ["AutoCapitalizeAfterPunctuation"] = value } });
            check(!s.Values.ContainsKey("CapitalizeStartOfText") && Equals(s.Values.TryGetValue("AutoCapitalizeAfterPunctuation", out var v) ? v : null, value == null ? null : int.Parse(value)), "capitals to " + value);
            var undone = s.Copy();
            check(Backup.Undo(undone, done) == 0 && undone.Text() == old.Text(), "capitals undo");
            foreach (var c in done) c.Undone = false;
            // The menu set it again: the old switch must not come back over it.
            s.Values["AutoCapitalizeAfterPunctuation"] = 7;
            check(Backup.Undo(s, done) == 1 && !s.Values.ContainsKey("CapitalizeStartOfText"), "capitals undone together or not at all");
        }

        // Turned off by hand after a restore turned it on: off it stays,
        // though that is what it was before.
        var both = new FakeStore { Values = { ["CapitalizeStartOfText"] = 1, ["AutoCapitalizeAfterPunctuation"] = 0 } };
        var capitals = Restore(both, new BackupData { Settings = new Dictionary<string, string> { ["AutoCapitalizeAfterPunctuation"] = "1" } });
        both.Values["AutoCapitalizeAfterPunctuation"] = 0;
        check(Backup.Undo(both, capitals) == 1 && !both.Values.ContainsKey("CapitalizeStartOfText"), "capitals turned off stay off");

        // Half undone, then changed by hand: the rest stays too.
        both = new FakeStore { Values = { ["CapitalizeStartOfText"] = 1, ["AutoCapitalizeAfterPunctuation"] = 0 } };
        capitals = Restore(both, new BackupData { Settings = new Dictionary<string, string> { ["AutoCapitalizeAfterPunctuation"] = "1" } });
        both.FailAt = both.Writes + 1;
        try { Backup.Undo(both, capitals); check(false, "half undo not refused"); }
        catch (UnauthorizedAccessException) { }
        both.Values["CapitalizeStartOfText"] = 0;
        check(Backup.Undo(both, capitals) == 1 && both.Values["CapitalizeStartOfText"] is int and 0 && both.Values["AutoCapitalizeAfterPunctuation"] is int and 1, "half undone, then changed");

        // A write refused at any point leaves everything as it was.
        var total = Other();
        Restore(total, Read(file));
        check(total.Writes >= 8, "writes: " + total.Writes);
        for (int i = 0; i < total.Writes; i++)
        {
            var s = Other();
            s.FailAt = i;
            try { Restore(s, Read(file)); check(false, "write " + i + " not refused"); }
            catch (UnauthorizedAccessException) { }
            check(s.Text() == Other().Text(), $"write {i} refused: {s.Text()}");
            s = Other();
            s.FailAt = i;
            s.Stuck = true;
            try { Restore(s, Read(file)); check(false, "stuck at " + i); }
            catch (UnauthorizedAccessException) { check(i == 0, "said unchanged, stuck at " + i); }
            catch (BackupHalfDoneException) { check(i > 0 && s.Text() != Other().Text(), "said half done, stuck at " + i); }
        }
        // Not JSON, though the reader takes some of these.
        const string entry = "{\"key\":\"a\",\"text\":\"b\"}";
        check(ReadText(Windows("\"macros\":[" + entry + " , " + entry.Replace("\"a\"", "\"c\"") + "]")).Macros.Count == 2, "a list as it should be");
        foreach (var bad in new[]
        {
            "\"macros\":[" + entry + entry.Replace("\"a\"", "\"c\"") + "]", "\"macros\":[" + entry + ",]", "\"macros\":[," + entry + "]",
            "\"macros\":[{\"key\":\"a\" \"text\":\"b\"}]", "\"macros\":[{\"key\":\"a\",\"text\":b}]", "\"macros\":[{key:\"a\",\"text\":\"b\"}]",
            "\"macros\":[" + entry + "] \"words\":[]", "\"words\":[] x", "\"words\":[01]", "\"words\":[1.]", "\"words\":[1e]", "\"words\":[tru]",
            "\"words\":[\"\\x\"]", "\"words\":[\"\\u12g4\"]", "\"words\":[\"a\nb\"]", "\"words\":[\"a]",
        })
            check(Refused(Windows(bad)) != null, "not JSON: " + bad);
        check(ReadText(Windows("\"words\":[\"khoai\"], \"x\":[-0.5e+3, 0, true, false, null, \"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e0\", {}, [ ]]")).Words.Count == 1, "every kind of JSON value");

        // Half of a surrogate pair: not a text the input method reads as counted here.
        var halves = ReadText(Windows("\"macros\":[{\"key\":\"a\",\"text\":\"\\udc00\"},{\"key\":\"b\",\"text\":\"x\\ud83d\"},{\"key\":\"c\",\"text\":\"\\ud83d\\ude00\"}]"));
        check(halves.Macros.Count == 1 && halves.Macros[0].Key == "c" && halves.Skipped == 2, "lone surrogates");

        // Only the abbreviations refused, after every other value went in.
        var half = Other();
        half.KeptStuck = true;
        try { Restore(half, Read(file)); check(false, "abbreviations not refused"); }
        catch (IOException) { }
        check(half.Text() == Other().Text(), "abbreviations refused: " + half.Text());
        half = Other();
        half.KeptGarbles = true;
        try { Restore(half, Read(file)); check(false, "spoiled file not refused"); }
        catch (BackupHalfDoneException) { }
        catch (IOException) { check(false, "a spoiled file said unchanged"); }
        // One value that cannot be put back leaves the others as they were.
        half = Other();
        half.FailAt = total.Writes - 1;
        half.RefuseBack = "InputMethod";
        try { Restore(half, Read(file)); check(false, "not refused"); }
        catch (BackupHalfDoneException e)
        {
            half.RefuseBack = null;
            half.FailAt = int.MaxValue;
            check(half.Text() != Other().Text() && e.Left.Count(c => !c.Undone) == 1, "one value stuck");
            check(Backup.Undo(half, e.Left) == 0, "undo after a stuck restore");
        }
        check(half.Text() == Other().Text(), "the others put back: " + half.Text());
        // An undo cut short goes on from there.
        there = Other();
        changes = Restore(there, Read(file));
        there.FailAt = there.Writes + 3;
        try { Backup.Undo(there, changes); check(false, "undo not refused"); }
        catch (UnauthorizedAccessException) { }
        check(Backup.Undo(there, changes) == 0 && there.Text() == Other().Text(), "undo goes on");

        // What cannot be read makes no backup, and nothing is written over it.
        foreach (var part in new[] { "Table", "DictionaryWords", "InputMethod", "CapitalizeStartOfText", "kept" })
        {
            var s = Other();
            if (part == "kept") s.KeptUnreadable = true; else s.Unreadable = part;
            try { Take(s); check(false, part + " unreadable, backed up"); }
            catch (IOException) { }
            try { Restore(s, Read(file)); check(false, part + " unreadable, restored"); }
            catch (IOException) { }
            check(s.Text() == Other().Text(), part + " unreadable, unchanged");
        }
        try { Take(new FakeStore { Values = { ["Table"] = "text" } }); check(false, "a table of another kind backed up"); }
        catch (IOException) { }

        // Files that are not one to restore.
        for (int cut = 0; cut < file.Length; cut += 37)
            check(Refused(Encoding.UTF8.GetString(file, 0, cut)) != null, "cut at " + cut);
        check(Refused(text + "x") != null, "more after the end");
        check(Refused("") != null && Refused("[]") != null && Refused("{}") != null && Refused("null") != null && Refused("hn:Hà Nội") != null, "not a backup");
        check(Refused(new string('[', 100000)) != null && Refused("{\"a\":" + string.Concat(Enumerable.Repeat("{\"a\":", 5000))) != null, "nested deep");
        check(Refused(text.Replace("\"version\": 1", "\"version\": 2")).Contains("mới hơn"), "a newer file");
        string Windows(string inside) => "{\"meta\":{\"version\":1},\"windows\":{" + inside + "}}";
        foreach (var bad in new[]
        {
            "", "\"settings\":[]", "\"settings\":null", "\"macros\":{}", "\"macros\":[1]", "\"macros\":[{\"key\":\"a\"}]", "\"macros\":[{\"key\":\"a b\",\"text\":\"x\"}]",
            "\"words\":\"a\"", "\"words\":[{}]", "\"words\":[\"a b\"]", "\"keptAbbreviations\":{\"ko\":1}",
        })
            check(Refused(Windows(bad)) != null, "damaged: " + bad);
        check(Refused("{\"windows\":{\"words\":[\"a\"]}}") != null, "no version");
        var big = new byte[Backup.MaxBytes + 1];
        try { Read(big); check(false, "too big"); }
        catch (BackupFileException) { }

        // Unset in a file from 1.3 or earlier meant on.
        var legacy = ReadText(Windows("\"settings\":{\"FixTypos\":null,\"ChatShorthand\":null,\"GuessDiacritics\":null}"));
        check(legacy.Settings["FixTypos"] == "1" && legacy.Settings["ChatShorthand"] == "1" && legacy.Settings["GuessDiacritics"] == null, "unset in an earlier file is on");

        // Parts the file lacks stay; entries this version cannot use are counted.
        there = Other();
        var part1 = ReadText("\uFEFF" + Windows("\"settings\":{\"InputMethod\":\"vni\",\"ModernStyle\":0,\"LearnDiacritics\":false,\"New\":\"1\",\"W2U\":\"all\",\"Log\":\"2\"}"));
        check(part1.Skipped == 3, "skipped settings: " + part1.Skipped);
        Restore(there, part1);
        check(there.Values["InputMethod"] as string == "VNI" && there.Values["ModernStyle"] is int and 0 && there.Values["LearnDiacritics"] is int and 0
            && there.Values["FixTypos"] is int and 0 && (there.Values["Table"] as string[]).Length == 1 && there.Kept.Contains("dc"), "only what the file has");
        var lists = ReadText(Windows("\"macros\":[{\"key\":\"VN\",\"text\":\"a\"},{\"key\":\"vn\",\"text\":\"b\"},{\"key\":\"x y\",\"text\":\"c\"},{\"key\":\"l\",\"text\":\"a\\nb\"}],"
            + "\"words\":[\"B\",\"a\",\"b\",\"a1\"],\"keptAbbreviations\":[\"KO\",\"nope\"]"));
        check(lists.Skipped == 4, "skipped in lists: " + lists.Skipped);
        check(lists.Macros.Count == 1 && lists.Macros[0].Text == "b" && string.Join(",", lists.Words) == "a,b" && string.Join(",", lists.Kept) == "ko", "lists cleaned");
        there = Other();
        var unknown = ReadText(Windows("\"keptAbbreviations\":[\"nope\"],\"words\":[]"));
        check(unknown.Kept == null && unknown.Skipped == 1 && Restore(there, unknown).Count == 0, "only abbreviations unknown here");
        // An empty list is the user's choice and clears the one here.
        there = Other();
        Restore(there, ReadText(Windows("\"macros\":[]")));
        check((there.Values["Table"] as string[]).Length == 0, "an empty table restored");

        // Learned words: only when asked for, as written, and never part of a restore.
        var words1 = "timsen-personal 1\n1\t4\tgemini\n2\t2\tđi\thọc\n";
        var mine = Take(Mine());
        check(mine.Learned == null && !text.Contains("learned"), "left out unless asked");
        mine.Learned = words1;
        var carried = Read(Backup.Write(mine, "1.2.0", now));
        check(carried.Learned == words1, "learned words as written");
        check(Restore(Mine(), carried).Count == 0, "learned words are not a setting");
        mine.Learned = "";
        check(Read(Backup.Write(mine, "1.2.0", now)).Learned == null, "nothing learned yet");
        check(ReadText(Windows("\"learned\":\"timsen-personal 1\\n\"")).Learned != null, "only learned words");
        check(ReadText(Windows("\"learned\":\"timsen-personal 1\\n01\\t+4\\tgemini\\n1\\t1099511627776\\ta\\n\"")).Learned != null, "numbers as the core reads them");
        foreach (var bad in new[] { "\"hello\"", "{}", "1", "null", "\"timsen-personal 12\\n\"",
            "\"timsen-personal 1\\n1\\tx\\tgemini\\n\"", "\"timsen-personal 1\\n2\\t1\\tgemini\\n\"", "\"timsen-personal 1\\n1\\t1\\tgem\"", "\"timsen-personal 1\\n\\n\"",
            "\"timsen-personal 1\\n1\\t4\\u0000\\tgemini\\n\"", "\"timsen-personal 1\\n1\\t\\tgemini\\n\"", "\"timsen-personal 1\\n1\\t++4\\tgemini\\n\"", "\"timsen-personal 1\\n1\\t1099511627777\\tgemini\\n\"" })
            check(Refused(Windows("\"learned\":" + bad)) != null, "learned damaged: " + bad);

        // A full table at its longest still fits the size limit.
        string Letters(int n) => string.Concat(Enumerable.Range(0, 4).Select(i => (char)('a' + n / (int)Math.Pow(26, i) % 26)));
        var full = new FakeStore { Values = { ["Table"] = Enumerable.Range(0, MacroRules.MaxEntries).Select(i => Letters(i) + new string('k', 28) + "\t" + string.Concat(Enumerable.Repeat("😀", MacroRules.MaxText))).ToArray() } };
        var fullFile = File(full);
        check(fullFile.Length < Backup.MaxBytes && Read(fullFile).Macros.Count == MacroRules.MaxEntries, "a full table: " + fullFile.Length);

        check(Backup.FileName(now) == "ngosen-backup-20261220-090507.json", Backup.FileName(now));
        var sample = Environment.GetEnvironmentVariable("BACKUP_SAMPLE");
        if (sample != null) System.IO.File.WriteAllBytes(sample, file);
    }
}
