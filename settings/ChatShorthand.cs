using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;

namespace NgoSen.Settings
{
    /// One chat abbreviation, as the list shows it.
    sealed class ShorthandEntry
    {
        public string Key { get; set; }
        public string Text { get; set; }
        public bool Kept { get; set; }
        public string ActionText => Kept ? "Bung lại" : "Để nguyên";
        public string ActionName => $"{ActionText} {Key}";
    }

    /// The chat abbreviations the input method expands ("ko" for "không"),
    /// and the ones the user keeps as typed. The table is the one the input
    /// method is built with (a Linux test checks the copy); the counts are
    /// in the file every app shares, which this window opens the way the
    /// input method does: alone, waiting a little for another program, and
    /// written in place, never replaced, so packaged apps keep reaching it.
    static class ChatShorthand
    {
        // The count the input method reads as kept as typed (KEEP_AFTER in
        // the core); older versions counted take-backs up to it.
        const int KeepAfter = 2;
        const int ErrorSharingViolation = 32;
        static readonly Encoding Utf8 = new UTF8Encoding(false);

        static string CountsPath => Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NgoSen", "kept-chat-shorthand");

        static readonly List<KeyValuePair<string, string>> table = LoadTable();

        static List<KeyValuePair<string, string>> LoadTable()
        {
            using (var s = typeof(ChatShorthand).Assembly.GetManifestResourceStream("chat-shorthand.tsv"))
            using (var r = new StreamReader(s, Utf8))
            {
                var all = new List<KeyValuePair<string, string>>();
                string line;
                while ((line = r.ReadLine()) != null)
                {
                    var tab = line.IndexOf('\t');
                    if (tab > 0) all.Add(new KeyValuePair<string, string>(line.Substring(0, tab), line.Substring(tab + 1)));
                }
                return all;
            }
        }

        /// Every abbreviation, those kept as typed first. When the counts
        /// cannot be read, none shows as kept and `error` says so.
        public static List<ShorthandEntry> Entries(out string error)
        {
            error = null;
            var kept = new HashSet<string>();
            try { kept = Kept(); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                error = "Không đọc được chữ nào đang để nguyên: tệp đang bận hoặc không mở được.";
            }
            return table
                .Select(p => new ShorthandEntry { Key = p.Key, Text = p.Value, Kept = kept.Contains(p.Key.ToLowerInvariant()) })
                .OrderBy(e => !e.Kept)
                .ThenBy(e => e.Key, StringComparer.Ordinal)
                .ToList();
        }

        /// Every abbreviation's key, as the table writes it.
        public static List<string> Keys => table.Select(p => p.Key).ToList();

        /// The keys kept as typed, in lower case. Throws IOException or
        /// UnauthorizedAccessException when the counts cannot be read.
        public static HashSet<string> Kept()
        {
            var kept = new HashSet<string>();
            string text;
            try
            {
                using (var f = OpenAlone(FileAccess.Read))
                    text = ReadAll(f);
            }
            // No file: nothing taken back yet.
            catch (FileNotFoundException) { return kept; }
            catch (DirectoryNotFoundException) { return kept; }
            foreach (var line in text.Split('\n'))
            {
                var tab = line.IndexOf('\t');
                if (tab <= 0) continue;
                if (int.TryParse(line.Substring(tab + 1).Trim(), out var n) && n >= KeepAfter)
                    kept.Add(line.Substring(0, tab).ToLowerInvariant());
            }
            return kept;
        }

        /// Keeps `key` as typed in every app: its line in the file says so.
        /// Throws IOException or UnauthorizedAccessException when the file
        /// cannot be changed.
        public static void KeepAsTyped(string key)
        {
            var line = $"{key.ToLowerInvariant()}\t{KeepAfter}\n";
            // Appended, even after an older version's count for the key, which
            // the input method ignores: a write cut short cannot lose the
            // other keys. Expanding again removes every line of the key.
            using (var f = OpenAlone(FileAccess.ReadWrite, FileMode.OpenOrCreate))
            {
                var text = ReadAll(f);
                var bytes = Utf8.GetBytes((text.Length > 0 && !text.EndsWith("\n") ? "\n" : "") + line);
                f.Seek(0, SeekOrigin.End);
                f.Write(bytes, 0, bytes.Length);
            }
        }

        /// Expands `key` again in every app: its count goes from the file.
        /// Throws IOException or UnauthorizedAccessException when the file
        /// cannot be changed.
        public static void ExpandAgain(string key)
        {
            var lower = key.ToLowerInvariant();
            FileStream f;
            try { f = OpenAlone(FileAccess.ReadWrite); }
            catch (FileNotFoundException) { return; }
            catch (DirectoryNotFoundException) { return; }
            using (f)
            {
                var lines = ReadAll(f).Split('\n').Where(l => l.Length > 0).ToList();
                var left = lines.Where(l => l.Split('\t')[0].ToLowerInvariant() != lower).ToList();
                if (left.Count == lines.Count) return;
                var bytes = Utf8.GetBytes(string.Concat(left.Select(l => l + "\n")));
                f.Position = 0;
                f.SetLength(0);
                f.Write(bytes, 0, bytes.Length);
            }
        }

        /// The counts file's bytes; null when there is none.
        public static byte[] ReadFile()
        {
            try
            {
                using (var f = OpenAlone(FileAccess.Read))
                using (var m = new MemoryStream())
                {
                    f.CopyTo(m);
                    return m.ToArray();
                }
            }
            catch (FileNotFoundException) { return null; }
            catch (DirectoryNotFoundException) { return null; }
        }

        /// Puts back what `ReadFile` gave, an empty file for none.
        public static void PutFile(byte[] bytes)
        {
            using (var f = OpenAlone(FileAccess.ReadWrite, FileMode.OpenOrCreate))
            {
                f.SetLength(0);
                if (bytes != null) f.Write(bytes, 0, bytes.Length);
            }
        }

        static string ReadAll(FileStream f)
        {
            using (var m = new MemoryStream())
            {
                f.CopyTo(m);
                return Utf8.GetString(m.ToArray());
            }
        }

        // Another program holds the file only to change a line.
        static FileStream OpenAlone(FileAccess access, FileMode mode = FileMode.Open)
        {
            for (int i = 0; i < 20; i++)
            {
                try { return new FileStream(CountsPath, mode, access, FileShare.None); }
                catch (IOException e) when ((e.HResult & 0xFFFF) == ErrorSharingViolation) { Thread.Sleep(5); }
            }
            return new FileStream(CountsPath, mode, access, FileShare.None);
        }
    }
}
