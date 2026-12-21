using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.Serialization.Json;
using System.Security;
using System.Text;
using System.Xml;
using System.Xml.Linq;

namespace NgoSen.Settings
{
    /// Where the settings live. Every call may throw one of
    /// `Backup.IsStoreError`.
    interface IBackupStore
    {
        /// A value as stored (int, string, string[]); null when unset.
        object Read(string name);

        /// Null removes the value.
        void Write(string name, object value);

        /// The chat abbreviations kept as typed, in lower case.
        HashSet<string> ReadKept();

        void WriteKept(string key, bool kept);
    }

    /// What a backup file holds. A null list is one the file does not have,
    /// which restoring leaves alone.
    sealed class BackupData
    {
        // Null for a setting that was never changed: restoring unsets it, so
        // it goes on following the default.
        public Dictionary<string, string> Settings;
        public List<MacroPair> Macros;
        public List<string> Words;
        public List<string> Kept;
        // What Đoán dấu learned, as the input method wrote it; null when the
        // user left it out. Not part of `Backup.Restore`, nor of its undo.
        public string Learned;
        // Entries of the file this version cannot use.
        public int Skipped;
        // From a Linux edition: `Words` join the ones here instead of
        // replacing them, and `Restore` counts how many were new in `Added`.
        public bool FromLinux;
        public int Added;
    }

    /// One value a restore wrote.
    sealed class BackupChange
    {
        // Null for an abbreviation, whose values are bools.
        public string Name;
        public string Abbreviation;
        public object Before;
        public object After;
        // Values that mean something only together: undone all or none.
        public string Group;
        // Put back by an undo that a store error then stopped.
        public bool Undone;
    }

    /// The file is not one to restore; the message is for the user.
    sealed class BackupFileException : Exception
    {
        public BackupFileException(string message) : base(message) { }
    }

    /// Restoring failed and some values could not be put back.
    sealed class BackupHalfDoneException : Exception
    {
        /// What could not be put back yet, for `Undo`; empty when only the
        /// abbreviations' file is not as it was.
        public readonly List<BackupChange> Left;

        public BackupHalfDoneException(List<BackupChange> left, Exception inner) : base("restore half done", inner) { Left = left; }
    }

    /// Backup files: every setting, the macros, the added words and the chat
    /// abbreviations kept as typed, as JSON.
    ///
    /// Everything sits under "windows": the Linux editions take any file with
    /// a top-level "config", "macros", "dictionary" or "learned" for their own
    /// and replace the user's lists with what it holds.
    static class Backup
    {
        public const int Version = 1;
        // A full macro table at its longest, each letter escaped, takes 12 MB;
        // the rest is for years of learned words.
        public const int MaxBytes = 64 * 1024 * 1024;

        const int MaxDepth = 16;

        // The first line of the input method's file of learned words.
        public const string LearnedHeader = "timsen-personal 1";
        // Its highest count of one line.
        const ulong MaxLearnedCount = 1UL << 40;

        internal const string Damaged = "Tệp sao lưu đã hỏng. Chưa đổi gì.";
        internal const string Newer = "Tệp này do bản Ngó Sen mới hơn tạo ra. Cập nhật Ngó Sen rồi khôi phục lại. Chưa đổi gì.";

        public const string Words = "DictionaryWords";
        public const string Macros = "Table";
        public const string Capitals = "AutoCapitalizeAfterPunctuation";
        // At 1 it still turns Capitals on, see Store.Get.
        public const string OldLineStart = "CapitalizeStartOfText";

        // A log level is for one report, not for the next machine.
        static readonly string[] leftOut = { "Log" };

        public static bool IsStoreError(Exception e) =>
            e is IOException || e is UnauthorizedAccessException || e is SecurityException;

        public static string FileName(DateTime now) => $"ngosen-backup-{now:yyyyMMdd-HHmmss}.json";

        /// What a file holds, for the message after restoring it.
        public static string Summary(BackupData data)
        {
            var parts = new List<string>();
            if (data.Settings != null) parts.Add($"{data.Settings.Count} cài đặt");
            if (data.Macros != null) parts.Add($"{data.Macros.Count} gõ tắt");
            if (data.FromLinux ? data.Added > 0 : data.Words != null)
                parts.Add(data.FromLinux ? $"thêm {data.Added} chữ của tôi" : $"{data.Words.Count} chữ của tôi");
            if (data.Kept != null) parts.Add($"{data.Kept.Count} chữ viết tắt để nguyên");
            return string.Join(", ", parts);
        }

        internal static IEnumerable<KeySpec> Covered(IEnumerable<KeySpec> specs) => specs.Where(s => !leftOut.Contains(s.Name));

        /// What the store holds now. Throws when any part cannot be read: an
        /// empty list in its place would clear the user's on restoring.
        public static BackupData Take(IBackupStore store, IEnumerable<KeySpec> specs, ICollection<string> abbreviations)
        {
            var data = new BackupData { Settings = new Dictionary<string, string>() };
            foreach (var spec in Covered(specs)) data.Settings[spec.Name] = Stored(spec, store.Read(spec.Name));
            if (store.Read(OldLineStart) is int old && old == 1) data.Settings[Capitals] = "1";
            foreach (var spec in Covered(specs).Where(s => SpelledOut.Contains(s.Name)))
                if (data.Settings[spec.Name] == null)
                    // An account install has not marked yet still has them on
                    // when unset (Store.Get); a DWORD it does not offer is off.
                    data.Settings[spec.Name] = store.Read("SettingsVersion") is int || store.Read(spec.Name) is int ? spec.Default : "1";
            var pairs = new List<MacroPair>();
            foreach (var line in Lines(store, Macros).Take(MacroRules.MaxEntries))
            {
                var tab = line.IndexOf('\t');
                if (tab > 0) pairs.Add(new MacroPair(line.Substring(0, tab), line.Substring(tab + 1)));
            }
            data.Macros = Usable(pairs, out _);
            data.Words = Usable(Lines(store, Words), out _);
            var kept = store.ReadKept();
            data.Kept = abbreviations.Select(a => a.ToLowerInvariant()).Where(kept.Contains).Distinct()
                .OrderBy(a => a, StringComparer.Ordinal).ToList();
            return data;
        }

        /// Written out even when unset: their default went from on to off, and
        /// a reader that knows only the earlier default (Linux 1.20.0, Windows
        /// 1.3) takes a missing value as on. Read back here, the default is
        /// unset again.
        internal static readonly string[] SpelledOut = { "ChatShorthand", "FixTypos" };

        /// The value as the input method takes it, null when it would use the default.
        static string Stored(KeySpec spec, object raw)
        {
            if (spec.Dword ? !(raw is int) : !(raw is string)) return null;
            return Known(spec, Convert.ToString(raw, System.Globalization.CultureInfo.InvariantCulture));
        }

        // Read by the input method once the settings are in, so checked here
        // first, as it reads them: how many words, their count, the words.
        internal static bool IsLearned(string text)
        {
            if (!text.StartsWith(LearnedHeader + "\n", StringComparison.Ordinal) || !text.EndsWith("\n")) return false;
            var body = text.Substring(LearnedHeader.Length + 1);
            if (body.Length == 0) return true;
            foreach (var line in body.Substring(0, body.Length - 1).Split('\n'))
            {
                var f = line.Split('\t');
                if (f.Length < 3 || f.Length > 5 || Count(f[0]) != (ulong)(f.Length - 2) || !(Count(f[1]) <= MaxLearnedCount)) return false;
            }
            return true;
        }

        // As Rust reads a number: a plus may come first. TryParse alone takes
        // a NUL after it too.
        static ulong? Count(string text)
        {
            var digits = text.StartsWith("+", StringComparison.Ordinal) ? text.Substring(1) : text;
            return digits.All(c => c >= '0' && c <= '9') && ulong.TryParse(digits, NumberStyles.None, CultureInfo.InvariantCulture, out var n) ? n : (ulong?)null;
        }

        internal static string Known(KeySpec spec, string text) =>
            spec.Values.FirstOrDefault(v => string.Equals(v, text, StringComparison.OrdinalIgnoreCase));

        static string[] Lines(IBackupStore store, string name)
        {
            var raw = store.Read(name);
            if (raw == null) return new string[0];
            return raw as string[] ?? throw new IOException($"{name} is not a list");
        }

        // Keys match without case and the later macro wins, as everywhere.
        internal static List<MacroPair> Usable(IEnumerable<MacroPair> pairs, out int skipped)
        {
            skipped = 0;
            var list = new List<MacroPair>();
            var at = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            foreach (var p in pairs)
            {
                if (!MacroRules.ValidKey(p.Key) || !MacroRules.ValidText(p.Text)) skipped++;
                else if (at.TryGetValue(p.Key, out var i)) list[i] = p;
                else if (list.Count >= MacroRules.MaxEntries) skipped++;
                else
                {
                    at[p.Key] = list.Count;
                    list.Add(p);
                }
            }
            return list;
        }

        static List<string> Usable(IEnumerable<string> raw, out int skipped)
        {
            skipped = 0;
            var words = new SortedSet<string>(StringComparer.Ordinal);
            foreach (var r in raw)
            {
                var word = WordRules.DictionaryWord(r);
                if (word == null || words.Count >= WordRules.MaxDictionaryWords && !words.Contains(word)) skipped++;
                else words.Add(word);
            }
            return words.ToList();
        }

        public static byte[] Write(BackupData data, string program, DateTime now)
        {
            XElement Text(string name, string value) =>
                value == null ? new XElement(name, new XAttribute("type", "null"))
                : new XElement(name, new XAttribute("type", "string"), value);
            XElement Node(string name, string type, IEnumerable<XElement> inside) =>
                new XElement(name, new XAttribute("type", type), inside);
            var root = Node("root", "object", new[]
            {
                Node("meta", "object", new[]
                {
                    Text("app", "ngosen"),
                    Text("edition", "windows"),
                    new XElement("version", new XAttribute("type", "number"), Version),
                    Text("program", program),
                    Text("made", now.ToString("yyyy-MM-dd'T'HH:mm:ss", System.Globalization.CultureInfo.InvariantCulture)),
                }),
                Node("windows", "object", new[]
                {
                    data.Learned == null ? null : Text("learned", data.Learned),
                    Node("settings", "object", data.Settings.Select(s => Text(s.Key, s.Value))),
                    Node("macros", "array", data.Macros.Select(m => Node("item", "object", new[] { Text("key", m.Key), Text("text", m.Text) }))),
                    Node("words", "array", data.Words.Select(w => Text("item", w))),
                    Node("keptAbbreviations", "array", data.Kept.Select(k => Text("item", k))),
                }),
            });
            using (var bytes = new MemoryStream())
            {
                using (var w = JsonReaderWriterFactory.CreateJsonWriter(bytes, new UTF8Encoding(false), false, true, "  "))
                    root.WriteTo(w);
                return bytes.ToArray();
            }
        }

        /// Reads and checks a whole file before anything is written. Throws
        /// BackupFileException when it is not one to restore. `bundled` gives
        /// the spelling dictionary, for files of the Linux editions.
        public static BackupData Read(byte[] bytes, IEnumerable<KeySpec> specs, ICollection<string> abbreviations, Func<IEnumerable<string>> bundled)
        {
            const string notOne = "Đây không phải tệp sao lưu của Ngó Sen, hoặc tệp đã hỏng. Chưa đổi gì.";
            const string damaged = Damaged;
            if (bytes.Length > MaxBytes) throw new BackupFileException("Tệp quá lớn để là tệp sao lưu của Ngó Sen. Chưa đổi gì.");
            XElement root;
            try
            {
                var bom = bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF ? 3 : 0;
                var quotas = new XmlDictionaryReaderQuotas
                {
                    MaxDepth = MaxDepth,
                    MaxStringContentLength = MaxBytes,
                    MaxArrayLength = MaxBytes,
                    MaxBytesPerRead = MaxBytes,
                    MaxNameTableCharCount = MaxBytes,
                };
                if (!IsJson(bytes, bom)) throw new BackupFileException(notOne);
                using (var r = JsonReaderWriterFactory.CreateJsonReader(bytes, bom, bytes.Length - bom, new UTF8Encoding(false, true), quotas, null))
                    root = XElement.Load(r);
            }
            catch (Exception e) when (e is XmlException || e is FormatException || e is ArgumentException || e is InvalidOperationException || e is OverflowException)
            {
                throw new BackupFileException(notOne);
            }
            if (Type(root) != "object") throw new BackupFileException(notOne);
            var meta = Part(root, "meta");
            var part = Part(root, "windows");
            if (part == null) return LinuxBackup.Read(root, specs, abbreviations, bundled) ?? throw new BackupFileException(notOne);
            if (Type(part) != "object" || meta == null || Type(meta) != "object"
                || !int.TryParse(Scalar(Part(meta, "version")), out var version) || version < 1)
                throw new BackupFileException(damaged);
            if (version > Version)
                throw new BackupFileException(Newer);

            var data = new BackupData();
            if (Part(part, "settings") is XElement settings)
            {
                if (Type(settings) != "object") throw new BackupFileException(damaged);
                data.Settings = new Dictionary<string, string>();
                foreach (var e in settings.Elements())
                {
                    var spec = Covered(specs).FirstOrDefault(s => s.Name == e.Name.LocalName);
                    var value = spec == null || Type(e) == "null" ? null : Known(spec, Scalar(e));
                    if (spec == null || value == null && Type(e) != "null") data.Skipped++;
                    else data.Settings[spec.Name] = SpelledOut.Contains(spec.Name) && value == spec.Default ? null : value;
                }
            }
            if (Items(part, "macros") is List<XElement> macros)
            {
                var pairs = macros.Select(m => new MacroPair(Scalar(Part(m, "key")), Scalar(Part(m, "text")))).ToList();
                if (pairs.Any(p => p.Key == null || p.Text == null)) throw new BackupFileException(damaged);
                data.Macros = Usable(pairs, out var skipped);
                // Nothing usable in a list with entries: writing it would only clear the user's.
                if (pairs.Count > 0 && data.Macros.Count == 0) throw new BackupFileException(damaged);
                data.Skipped += skipped;
            }
            if (Texts(part, "words") is List<string> words)
            {
                data.Words = Usable(words, out var skipped);
                if (words.Count > 0 && data.Words.Count == 0) throw new BackupFileException(damaged);
                data.Skipped += skipped;
            }
            if (Texts(part, "keptAbbreviations") is List<string> kept) TakeKept(kept, abbreviations, data);
            if (Part(part, "learned") is XElement learned)
            {
                if (Type(learned) != "string" || learned.Value.Length > 0 && !IsLearned(learned.Value))
                    throw new BackupFileException(damaged);
                if (learned.Value.Length > 0) data.Learned = learned.Value;
            }
            if (data.Settings == null && data.Macros == null && data.Words == null && data.Kept == null && data.Learned == null)
                throw new BackupFileException(damaged);
            return data;

            List<XElement> Items(XElement parent, string name)
            {
                var e = Part(parent, name);
                if (e == null) return null;
                if (Type(e) != "array") throw new BackupFileException(damaged);
                return e.Elements().ToList();
            }

            List<string> Texts(XElement parent, string name)
            {
                var found = Items(parent, name)?.Select(Scalar).ToList();
                if (found != null && found.Contains(null)) throw new BackupFileException(damaged);
                return found;
            }
        }

        /// The chat abbreviations a file keeps as typed, those this version
        /// expands, into `data`.
        internal static void TakeKept(List<string> kept, IEnumerable<string> abbreviations, BackupData data)
        {
            var known = new HashSet<string>(abbreviations.Select(a => a.ToLowerInvariant()));
            data.Kept = kept.Select(k => k.ToLowerInvariant()).Where(known.Contains).Distinct().ToList();
            data.Skipped += kept.Count(k => !known.Contains(k.ToLowerInvariant()));
            // None this version expands: nothing to put in place of the user's.
            if (kept.Count > 0 && data.Kept.Count == 0) data.Kept = null;
        }

        /// Whether the bytes from `i` on are one JSON value and nothing else.
        /// The reader takes a file cut short, and a list without its commas as
        /// its first entry, which would replace the user's whole list.
        static bool IsJson(byte[] json, int i)
        {
            return Value(0) && Next() < 0;

            // The next byte that is not a space, or -1 at the end.
            int Next()
            {
                while (i < json.Length && (json[i] == ' ' || json[i] == '\t' || json[i] == '\r' || json[i] == '\n')) i++;
                return i < json.Length ? json[i] : -1;
            }

            bool Take(char c)
            {
                if (Next() != c) return false;
                i++;
                return true;
            }

            bool Value(int depth)
            {
                switch (Next())
                {
                    case '{': return Items('}', depth, named: true);
                    case '[': return Items(']', depth, named: false);
                    case '"': return Text();
                    case 't': return Word("true");
                    case 'f': return Word("false");
                    case 'n': return Word("null");
                    default: return Number();
                }
            }

            bool Items(char end, int depth, bool named)
            {
                if (depth >= MaxDepth) return false;
                i++;
                if (Take(end)) return true;
                do
                {
                    if (named && !(Next() == '"' && Text() && Take(':'))) return false;
                    if (!Value(depth + 1)) return false;
                }
                while (Take(','));
                return Take(end);
            }

            bool Text()
            {
                for (i++; i < json.Length; i++)
                {
                    if (json[i] == '"')
                    {
                        i++;
                        return true;
                    }
                    if (json[i] < ' ') return false;
                    if (json[i] != '\\') continue;
                    if (++i >= json.Length) return false;
                    if (json[i] == 'u')
                    {
                        for (int n = 0; n < 4; n++)
                            if (++i >= json.Length || !Uri.IsHexDigit((char)json[i])) return false;
                    }
                    else if ("\"\\/bfnrt".IndexOf((char)json[i]) < 0) return false;
                }
                return false;
            }

            bool Word(string word)
            {
                foreach (var c in word)
                    if (i >= json.Length || json[i++] != c) return false;
                return true;
            }

            bool Digits()
            {
                var from = i;
                while (i < json.Length && json[i] >= '0' && json[i] <= '9') i++;
                return i > from;
            }

            bool Is(char c) => i < json.Length && json[i] == c;

            bool Number()
            {
                if (Is('-')) i++;
                if (Is('0')) i++;
                else if (!Digits()) return false;
                if (Is('.'))
                {
                    i++;
                    if (!Digits()) return false;
                }
                if (!Is('e') && !Is('E')) return true;
                i++;
                if (Is('+') || Is('-')) i++;
                return Digits();
            }
        }

        internal static string Type(XElement e) => (string)e.Attribute("type") ?? "string";

        internal static XElement Part(XElement parent, string name) => parent.Elements(name).LastOrDefault();

        /// Text, or a number or true/false edited in by hand; null for anything else.
        internal static string Scalar(XElement e)
        {
            if (e == null) return null;
            switch (Type(e))
            {
                case "string":
                case "number": return e.Value;
                case "boolean": return e.Value == "true" ? "1" : "0";
                default: return null;
            }
        }

        /// Writes what the file holds and returns what changed, for `Undo`.
        /// When a write fails, puts back those before it and throws the store's
        /// error, or BackupHalfDoneException when they cannot be put back.
        public static List<BackupChange> Restore(IBackupStore store, BackupData data, IEnumerable<KeySpec> specs, ICollection<string> abbreviations)
        {
            // Everything is read first: a store that cannot be read is not written.
            var changes = new List<BackupChange>();
            HashSet<string> keptBefore = null;
            BackupChange Change(string name, object after, string group = null) =>
                new BackupChange { Name = name, Before = store.Read(name), After = after, Group = group ?? name };
            // A group is kept whole, so Undo sees a later change to any of it.
            void Want(params BackupChange[] group)
            {
                if (group.Any(c => !Same(c.Before, c.After))) changes.AddRange(group);
            }
            if (data.Settings != null)
                foreach (var spec in Covered(specs))
                {
                    if (!data.Settings.TryGetValue(spec.Name, out var value)) continue;
                    // Unset is on there for these, in an account install has not marked.
                    if (value == null && SpelledOut.Contains(spec.Name) && !(store.Read("SettingsVersion") is int)) value = spec.Default;
                    var change = Change(spec.Name, value == null ? null : spec.Dword ? int.Parse(value) : (object)value);
                    if (spec.Name == Capitals) Want(change, Change(OldLineStart, null, Capitals));
                    else Want(change);
                }
            if (data.Macros != null) WantList(Macros, data.Macros.Select(m => m.Key + "\t" + m.Text));
            if (data.Words != null && data.FromLinux)
            {
                var mine = Usable(Lines(store, Words), out _);
                var joined = Usable(mine.Concat(data.Words), out var over);
                data.Added = joined.Count - mine.Count;
                data.Skipped += over;
                if (data.Added > 0) WantList(Words, joined);
            }
            else if (data.Words != null) WantList(Words, data.Words);
            if (data.Kept != null)
            {
                var kept = keptBefore = store.ReadKept();
                foreach (var key in abbreviations.Select(a => a.ToLowerInvariant()).Distinct())
                    if (kept.Contains(key) != data.Kept.Contains(key))
                        changes.Add(new BackupChange { Abbreviation = key, Before = kept.Contains(key), After = data.Kept.Contains(key), Group = "kept " + key });
            }

            var written = new List<BackupChange>();
            try
            {
                foreach (var change in changes.Where(c => !Same(c.Before, c.After)))
                {
                    Put(store, change, change.After);
                    written.Add(change);
                }
            }
            catch (Exception e) when (IsStoreError(e))
            {
                // One that cannot be put back does not stop the others.
                Exception stuck = null;
                foreach (var change in changes) change.Undone = !written.Contains(change);
                foreach (var change in Enumerable.Reverse(written))
                {
                    try
                    {
                        Put(store, change, change.Before);
                        change.Undone = true;
                    }
                    catch (Exception again) when (IsStoreError(again)) { stuck = again; }
                }
                // All of them share one file, which the refused write may have changed.
                try
                {
                    if (keptBefore != null && !keptBefore.SetEquals(store.ReadKept())) stuck = stuck ?? e;
                }
                catch (Exception again) when (IsStoreError(again)) { stuck = again; }
                if (stuck != null) throw new BackupHalfDoneException(changes.Any(c => !c.Undone) ? changes : new List<BackupChange>(), stuck);
                throw;
            }
            return changes;

            void WantList(string name, IEnumerable<string> lines)
            {
                var after = lines.ToArray();
                // No list and an empty one are the same to the input method.
                if (after.Length > 0 || store.Read(name) is string[] has && has.Length > 0) Want(Change(name, after));
            }
        }

        /// Puts back what a restore replaced and returns how many values it
        /// left, as they were changed again since. After a store error it can
        /// be called again for the rest.
        public static int Undo(IBackupStore store, List<BackupChange> changes)
        {
            var kept = changes.Any(c => c.Abbreviation != null) ? store.ReadKept() : null;
            var left = 0;
            var todo = new List<BackupChange>();
            foreach (var group in changes.GroupBy(c => c.Group).Where(g => g.Any(c => !c.Undone)))
            {
                var now = group.Select(c => (Change: c, Value: c.Abbreviation != null ? kept.Contains(c.Abbreviation) : store.Read(c.Name))).ToList();
                if (now.All(n => Same(n.Value, n.Change.Undone ? n.Change.Before : n.Change.After))) todo.AddRange(group.Where(c => !c.Undone));
                else left++;
            }
            foreach (var change in Enumerable.Reverse(todo))
            {
                if (!Same(change.Before, change.After)) Put(store, change, change.Before);
                change.Undone = true;
            }
            return left;
        }

        static void Put(IBackupStore store, BackupChange change, object value)
        {
            if (change.Abbreviation != null) store.WriteKept(change.Abbreviation, (bool)value);
            else store.Write(change.Name, value);
        }

        static bool Same(object a, object b) =>
            a is string[] x && b is string[] y ? x.SequenceEqual(y)
            : a is byte[] m && b is byte[] n ? m.SequenceEqual(n)
            : Equals(a, b);
    }
}
