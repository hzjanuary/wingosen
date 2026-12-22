using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Xml.Linq;

namespace NgoSen.Settings
{
    /// Backup files of the Linux editions (fcitx5 and IBus write the same
    /// kind), turned into what this version keeps.
    static class LinuxBackup
    {
        static readonly string[] names =
        {
            "config", "macros", "keymaps", "rules", "switches", "emoji_words", "emoji_apps",
            "teencode_apps", "suggest_apps", "latex_apps", "dictionary", "dictionary_added", "learned", "kept_shorthand",
        };

        // Windows name, Linux name; the others are the same in both.
        static readonly Dictionary<string, string> renamed = new Dictionary<string, string>
        {
            ["Macros"] = "EnableMacro",
            ["CapitalizeMacros"] = "CapitalizeMacro",
            ["LockWordKey"] = "LockWordModifier",
            ["TrayIcon"] = "TrayIconKind",
            ["ConvertHotkey"] = "ConvertKey",
        };

        // Windows name, then Linux value and Windows value.
        static readonly Dictionary<string, Dictionary<string, string>> values = new Dictionary<string, Dictionary<string, string>>
        {
            ["LockWordKey"] = Map("Ctrl", "ctrl", "Shift", "shift", "Disabled", "off"),
            ["TrayIcon"] = Map("Colour icon", "colour", "V / E", "letters"),
            // Only 1.15 to 1.17 wrote it; the last two became "Three times" there.
            ["KeepAfter"] = Map("Once", "1", "Two times", "2", "Three times", "3", "Five times", "3", "Never", "3"),
            ["ConvertCase"] = Map("Keep", "0", "UPPER CASE", "1", "lower case", "2", "Sentence case", "3", "Title Case", "4"),
            ["ConvertHotkey"] = Map("", "off", "Control+Shift+F9", "ctrl+shift+f9", "Control+Alt+F9", "ctrl+alt+f9"),
        };

        // Misspellings earlier versions had in their dictionary. A file holds
        // the dictionary of its day, and as added words these would never be
        // corrected again.
        const string dropped = "aỏi biêt bìh côt gém gềnh hũu kcách kgông khyển lâp lưc môt mộl nghiênh nghoèo nghuếch "
            + "ngèo ngẹt ngệch ngịu nhiêt quuyết quạp sgần thữc tiẻn tryền têt viêc viọng đôc đẵ ũu";

        const string myWordsHeader = "ngosen-my-words 1";

        static Dictionary<string, string> Map(params string[] pairs)
        {
            var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            for (int i = 0; i < pairs.Length; i += 2) map[pairs[i]] = pairs[i + 1];
            return map;
        }

        /// The spelling dictionary of the pinned core (tools/word-lists.sh).
        public static IEnumerable<string> Bundled()
        {
            using (var s = typeof(LinuxBackup).Assembly.GetManifestResourceStream("vietnamese.cm.dict"))
            using (var r = new StreamReader(s, Encoding.UTF8))
                return Lines(r.ReadToEnd());
        }

        /// Null when the file is not a backup of a Linux edition.
        public static BackupData Read(XElement root, IEnumerable<KeySpec> specs, IEnumerable<string> abbreviations, Func<IEnumerable<string>> bundled)
        {
            if (!names.Any(n => Backup.Part(root, n) != null)) return null;
            if (Backup.Part(root, "meta") is XElement meta)
            {
                if (Backup.Type(meta) != "object") throw Damaged();
                // Emoji words or learned words to share, not a backup.
                if (Backup.Part(meta, "kind") != null) return null;
                if (Backup.Part(meta, "version") is XElement v)
                {
                    if (!int.TryParse(Backup.Scalar(v), out var version) || version < 1) throw Damaged();
                    if (version > 1) throw new BackupFileException(Backup.Newer);
                }
            }
            var data = new BackupData { FromLinux = true };
            if (Part(root, "config", "object") is XElement config) ReadSettings(config, specs, data);
            if (Part(root, "macros", "array") is XElement macros) ReadMacros(macros, data);
            ReadWords(root, bundled, data);
            // The chat abbreviations turned off there. A file without them
            // leaves the ones here.
            if (Part(root, "kept_shorthand", "array") is XElement kept)
                Backup.TakeKept(kept.Elements().Select(e => Backup.Scalar(e) ?? throw Damaged()).ToList(), abbreviations, data);
            if (data.Settings == null && data.Macros == null && data.Words == null && data.Kept == null && data.Learned == null)
                throw new BackupFileException("Tệp này của Ngó Sen trên Linux, không có gì bản Windows dùng được. Chưa đổi gì.");
            return data;
        }

        static BackupFileException Damaged() => new BackupFileException(Backup.Damaged);

        static XElement Part(XElement parent, string name, string type)
        {
            var e = Backup.Part(parent, name);
            if (e == null || Backup.Type(e) == "null") return null;
            return Backup.Type(e) == type ? e : throw Damaged();
        }

        static void ReadSettings(XElement config, IEnumerable<KeySpec> specs, BackupData data)
        {
            var found = new Dictionary<string, string>();
            foreach (var spec in Backup.Covered(specs))
            {
                // Settings only Linux has are not counted: there are dozens.
                var e = Backup.Part(config, renamed.TryGetValue(spec.Name, out var other) ? other : spec.Name);
                if (e == null && spec.Name == "LockWordKey")
                {
                    // Its name up to 1.5, when it was off unless chosen.
                    e = Backup.Part(config, "MacroSkipTriggerModifier");
                    if (Backup.Scalar(e) == "Disabled") continue;
                }
                if (e == null) continue;
                var value = Value(spec, spec.Name == "ConvertHotkey" ? Key(e) : Backup.Scalar(e));
                if (value == null) data.Skipped++;
                else found[spec.Name] = value;
            }
            // Files from before these were split, read as Linux upgrades them.
            if (Switch(Backup.Scalar(Backup.Part(config, Backup.OldLineStart))) == "1") found[Backup.Capitals] = "1";
            if (found.TryGetValue("GuessDiacritics", out var guess) && Backup.Part(config, "FixTypos") == null)
            {
                found["FixTypos"] = guess;
                found["GuessDiacritics"] = "0";
            }
            if (found.Count == 0) return;
            // Linux writes every setting, changed or not. One at its default
            // goes back to never changed and follows the default.
            data.Settings = Backup.Covered(specs).Where(s => found.ContainsKey(s.Name))
                .ToDictionary(s => s.Name, s => found[s.Name] == s.Default && !Backup.SpelledOut.Contains(s.Name) ? null : found[s.Name]);
        }

        static string Value(KeySpec spec, string text)
        {
            if (text == null) return null;
            if (values.TryGetValue(spec.Name, out var map)) return map.TryGetValue(text, out var value) ? value : null;
            return Backup.Known(spec, spec.Dword ? Switch(text) ?? text : text);
        }

        static string Switch(string text) =>
            text == null ? null
            : text.Equals("True", StringComparison.OrdinalIgnoreCase) ? "1"
            : text.Equals("False", StringComparison.OrdinalIgnoreCase) ? "0" : text;

        /// A list of keys, {"0": "Control+Shift+F9"}; empty text for none.
        /// The reader gives a name that is a number another one, so the
        /// children are taken as they come.
        static string Key(XElement e)
        {
            if (Backup.Type(e) != "object") return Backup.Scalar(e);
            var keys = e.Elements().Select(Backup.Scalar).ToList();
            return keys.Count == 0 ? "" : keys.Count == 1 ? keys[0] : null;
        }

        static void ReadMacros(XElement macros, BackupData data)
        {
            var pairs = macros.Elements().Select(m => new MacroPair(Backup.Scalar(Backup.Part(m, "Key")), Backup.Scalar(Backup.Part(m, "Value")))).ToList();
            if (pairs.Any(p => p.Key == null || p.Text == null)) throw Damaged();
            var usable = Backup.Usable(pairs, out var skipped);
            data.Skipped += skipped;
            // Empty there says nothing about the table here.
            if (usable.Count > 0) data.Macros = usable;
        }

        /// The words the user added. The dictionary in the file is the whole
        /// spelling dictionary with their changes.
        static void ReadWords(XElement root, Func<IEnumerable<string>> bundled, BackupData data)
        {
            var words = new SortedSet<string>(StringComparer.Ordinal);
            var dictionary = Part(root, "dictionary", "string");
            if (Part(root, "dictionary_added", "array") is XElement added)
            {
                foreach (var e in added.Elements()) Add(Backup.Scalar(e) ?? throw Damaged());
            }
            else if (dictionary != null)
            {
                foreach (var line in Lines(dictionary.Value)) Add(line);
            }
            if (words.Count > 0)
            {
                // Out of the added ones too: a dictionary edited in an earlier
                // version keeps its misspellings.
                words.ExceptWith(bundled().Select(WordRules.DictionaryWord));
                words.ExceptWith(dropped.Split(' '));
            }
            if (Part(root, "learned", "object") is XElement learned)
            {
                var text = Part(learned, "dictionary", "string")?.Value ?? "";
                if (text.Length > 0 && !Backup.IsLearned(text)) throw Damaged();
                if (text.Length > 0) data.Learned = text;
                // The words the user added for Đoán dấu: one list does both here.
                // Phrases have no place in it.
                var mine = Lines(Part(learned, "my_words", "string")?.Value ?? "").ToList();
                if (mine.Count > 0 && mine[0].Trim() != myWordsHeader) throw Damaged();
                var own = mine.Skip(1).Count(Add);
                // On Linux they count whether or not the dictionary is on.
                if (own > 0)
                {
                    data.Settings = data.Settings ?? new Dictionary<string, string>();
                    data.Settings["EnableDictionary"] = "1";
                }
            }
            if (words.Count > 0) data.Words = words.ToList();

            bool Add(string raw)
            {
                var word = WordRules.DictionaryWord(raw);
                if (word == null) data.Skipped++;
                else words.Add(word);
                return word != null;
            }
        }

        static IEnumerable<string> Lines(string text) =>
            text.Split('\n').Select(l => l.Trim()).Where(l => l.Length > 0);
    }
}
