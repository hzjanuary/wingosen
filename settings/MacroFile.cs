using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;

namespace NgoSen.Settings
{
    /// What a macro key and text may be: the input method's rules
    /// (crates/wingosen-typing/src/macros.rs); a Linux test checks the
    /// constants match it.
    static class MacroRules
    {
        public const int MaxKey = 32;
        public const int MaxText = 500;
        public const int MaxEntries = 2000;
        // Letters other than a to z that Vietnamese typing makes.
        public const string VietnameseLetters = "àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ";
        // Keyboard symbols a key may hold: not a space, which ends the key,
        // nor a colon, which parts key from text in macro files.
        public const string KeySymbols = ",;.\"'!?<>=+-*/\\_~`@#$%^&(){}[]|";

        // Letters the keyboard types, or a key with symbols.
        public static bool ValidKey(string key) =>
            key.Length >= 1 && key.Length <= MaxKey && (key.All(TypableLetter) || SymbolKey(key));

        // Symbols, maybe mixed with plain letters and digits: the keys as
        // typed, replaced once Space ends them. # and ; start comments in
        // macro files.
        public static bool SymbolKey(string key) =>
            !key.StartsWith("#") && !key.StartsWith(";")
            && key.Any(c => KeySymbols.IndexOf(c) >= 0)
            && key.All(c => KeySymbols.IndexOf(c) >= 0 || c < 128 && char.IsLetterOrDigit(c));

        public static bool TypableLetter(char c) =>
            c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || VietnameseLetters.IndexOf(char.ToLowerInvariant(c)) >= 0;

        // One line: a line break would run a half-typed command in a terminal.
        public static bool ValidText(string text) => text.Length >= 1 && CodePoints(text) <= MaxText && !text.Any(BreaksLine) && WholeCharacters(text);

        public static bool BreaksLine(char c) => char.IsControl(c) || c == '\u2028' || c == '\u2029';

        // Half of a surrogate pair alone, which a file can hold escaped: the
        // input method would read another text than the one counted here.
        static bool WholeCharacters(string s)
        {
            for (int i = 0; i < s.Length; i++)
                if (char.IsSurrogate(s[i]) && !(i + 1 < s.Length && char.IsSurrogatePair(s[i], s[++i]))) return false;
            return true;
        }

        public static int CodePoints(string s) => s.Count(c => !char.IsLowSurrogate(c));

        public static bool SameKey(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);
    }

    /// One macro, as a file or the table holds it.
    sealed class MacroPair
    {
        public string Key;
        public string Text;
        public MacroPair(string key, string text) { Key = key; Text = text; }
    }

    /// Macro lists in Unikey's text file, which Ngó Sen on Linux reads too: one `key:text` per line under a header Unikey reads.
    /// ibus-bamboo splits at every colon, so it drops a text holding one.
    /// Files this window saved before, one `key<TAB>text` per line, read too.
    static class MacroFile
    {
        // Unikey reads the version from this line; 1 means UTF-8 text.
        public const string Header = ";DO NOT DELETE THIS LINE*** version=1 ***";
        public const string FileName = "ngosen-macros.txt";

        /// The file's text; null when it is not Unicode, as a file Unikey
        /// saved in an older Vietnamese encoding. Unikey on Windows may save
        /// UTF-16, which only a byte order mark tells apart.
        public static string Decode(byte[] bytes)
        {
            try
            {
                if (bytes.Length >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE)
                    return new UnicodeEncoding(false, false, true).GetString(bytes, 2, bytes.Length - 2);
                if (bytes.Length >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF)
                    return new UnicodeEncoding(true, false, true).GetString(bytes, 2, bytes.Length - 2);
                // Decoded by hand: reading with an encoding swaps it for a
                // lax one at a byte order mark.
                var bom = bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF ? 3 : 0;
                return new UTF8Encoding(false, true).GetString(bytes, bom, bytes.Length - bom);
            }
            catch (DecoderFallbackException)
            {
                return null;
            }
        }

        /// The usable macros of a file, one per key (the later line wins,
        /// in the earlier one's place), and the numbers of the lines that
        /// hold none. Blank lines, comments and Unikey's header are neither.
        public static List<MacroPair> Parse(string text, List<int> skipped)
        {
            var found = new List<MacroPair>();
            // Where each key, without case, sits in `found`.
            var at = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            // Lines break at CR and LF only: a text may hold U+2028, which
            // the rules then refuse.
            var lines = text.Split(new[] { "\r\n", "\n", "\r" }, StringSplitOptions.None);
            for (int i = 0; i < lines.Length; i++)
            {
                // Files joined together keep each one's byte order mark.
                var line = lines[i].TrimStart('\uFEFF');
                var trimmed = line.Trim();
                // Unikey's header line starts with ; as comments do; fcitx5-unikey
                // writes it without one.
                if (trimmed.Length == 0 || trimmed.StartsWith(";") || trimmed.StartsWith("#")) continue;
                if (i == 0 && trimmed.TrimStart('\uFEFF').StartsWith("DO NOT DELETE THIS LINE***")) continue;
                // No key holds a tab or a colon, so the first of them ends
                // the key: `url<TAB>https://…` and `k:a<TAB>b` both cut right.
                var cut = line.IndexOfAny(new[] { '\t', ':' });
                var key = cut > 0 ? line.Substring(0, cut).Trim() : "";
                // The text stays as written: spaces in it are the user's.
                var value = cut > 0 ? line.Substring(cut + 1) : "";
                if (!MacroRules.ValidKey(key) || !MacroRules.ValidText(value))
                {
                    skipped.Add(i + 1);
                    continue;
                }
                if (at.TryGetValue(key, out var i0)) found[i0] = new MacroPair(key, value);
                else
                {
                    at[key] = found.Count;
                    found.Add(new MacroPair(key, value));
                }
            }
            return found;
        }

        /// What adding a file's macros to the user's gives.
        public sealed class Merged
        {
            public List<MacroPair> Entries;
            public int Added;
            // The file's macros for keys the user has with another text.
            public List<MacroPair> Differing = new List<MacroPair>();
            // Keys left out because the table is full.
            public int NoRoom;
            // Added keys with symbols.
            public int AddedSymbols;
        }

        /// Adds the file's macros to the user's. A key the user already has
        /// keeps the user's text; the table stops at MaxEntries.
        public static Merged Merge(IEnumerable<MacroPair> own, IEnumerable<MacroPair> found)
        {
            var merged = new Merged { Entries = own.Select(p => new MacroPair(p.Key, p.Text)).ToList() };
            var have = new Dictionary<string, MacroPair>(StringComparer.OrdinalIgnoreCase);
            foreach (var p in merged.Entries) have[p.Key] = p;
            foreach (var pair in found)
            {
                if (have.TryGetValue(pair.Key, out var mine))
                {
                    if (mine.Text != pair.Text) merged.Differing.Add(pair);
                }
                else if (merged.Entries.Count >= MacroRules.MaxEntries) merged.NoRoom++;
                else
                {
                    var added = new MacroPair(pair.Key, pair.Text);
                    merged.Entries.Add(added);
                    have[added.Key] = added;
                    merged.Added++;
                    if (MacroRules.SymbolKey(added.Key)) merged.AddedSymbols++;
                }
            }
            return merged;
        }

        /// The user's macros with the file's text for the keys that differed.
        public static List<MacroPair> TakeFromFile(IEnumerable<MacroPair> own, IEnumerable<MacroPair> differing) =>
            own.Select(p => new MacroPair(p.Key,
                differing.FirstOrDefault(d => MacroRules.SameKey(d.Key, p.Key))?.Text ?? p.Text)).ToList();

        // Unikey's reader (unikey/keycons.h and mactab.cpp, as fcitx5-unikey
        // ships it) cuts a key to 15 bytes and reads a line of 1039 bytes
        // with its line break, the rest as a row of its own.
        public const int UnikeyMaxKey = 15;
        const int UnikeyMaxLine = 1024 + 16 - 1;
        // Unikey for Windows holds 8192 rows and 512 KB of keys and texts as
        // 4-byte characters, each ended by a zero (said of 4.6 RC2, not
        // checked here); past them it drops rows.
        const int UnikeyMaxRows = 8192;
        const int UnikeyMemory = 512 * 1024;

        /// The table as this window stored it: one `key<TAB>text` per line,
        /// for a copy that keeps every row.
        public static byte[] WriteTabs(IEnumerable<MacroPair> entries) =>
            new UTF8Encoding(false).GetBytes(string.Concat(entries.Select(p => p.Key + "\t" + p.Text + "\r\n")));

        // Unikey reads the rest of a longer line as a row of its own, and cuts
        // a longer key to one that may be another key: either could make a
        // macro the user never had. Its decoder drops characters beyond the
        // Basic Multilingual Plane (emoji).
        static bool FitsUnikey(MacroPair p) =>
            Encoding.UTF8.GetByteCount(p.Key) <= UnikeyMaxKey
            && Encoding.UTF8.GetByteCount(p.Key) + 1 + Encoding.UTF8.GetByteCount(p.Text) + 2 <= UnikeyMaxLine
            && !(p.Key + p.Text).Any(char.IsSurrogate);

        /// The rows Unikey reads as they are, in order: the Unikey file holds
        /// these only.
        public static List<MacroPair> UnikeyRows(IEnumerable<MacroPair> entries)
        {
            var kept = new List<MacroPair>();
            long memory = 0;
            foreach (var p in entries.Where(FitsUnikey))
            {
                var size = 4L * (p.Key.Length + 1 + p.Text.Length + 1);
                if (kept.Count >= UnikeyMaxRows || memory + size > UnikeyMemory) continue;
                memory += size;
                kept.Add(p);
            }
            return kept;
        }

        /// The file Unikey reads, in UTF-8 as the header says, with the rows
        /// it reads as they are (`UnikeyRows`).
        public static byte[] Write(IEnumerable<MacroPair> entries)
        {
            var lines = new[] { Header }.Concat(UnikeyRows(entries).Select(p => p.Key + ":" + p.Text));
            return new UTF8Encoding(false).GetBytes(string.Join("\r\n", lines) + "\r\n");
        }

        // A message names this many keys or line numbers, then says how
        // many more there are.
        const int MostNamed = 5;

        public static string Some<T>(IReadOnlyCollection<T> items)
        {
            var shown = string.Join(", ", items.Take(MostNamed));
            return items.Count > MostNamed ? $"{shown} và {items.Count - MostNamed} chỗ nữa" : shown;
        }
    }
}
