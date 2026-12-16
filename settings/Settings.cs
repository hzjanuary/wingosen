using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.AccessControl;
using System.Security.Principal;
using Microsoft.Win32;

namespace NgoSen.Settings
{
    /// One setting from keys.tsv, the table the input method follows too.
    sealed class KeySpec
    {
        public string Name;
        public bool Dword;
        public string Default;
        public string[] Values;
    }

    /// What a setting held before a change, for Undo: null when it was unset.
    sealed class Saved
    {
        // The key under HKCU the value lives in.
        public string Path;
        public string Name;
        public object Before;
        // What the save wrote: Undo is offered only while it is still there.
        public object After;
        public RegistryValueKind Kind;
        // False when running apps were not told: they keep the old settings.
        public bool Applied;
        // A change saved together with this one, undone with it.
        public Saved Also;
    }

    /// Reads and writes HKCU\Software\NgoSen. Every write tells the running
    /// input method to read its settings again.
    static class Store
    {
        const string KeyPath = @"Software\NgoSen";
        // The macro table: its own key, which app containers may not read.
        const string MacrosPath = KeyPath + @"\Macros";
        const string TableName = "Table";

        static readonly Dictionary<string, KeySpec> keys = Load();

        static Dictionary<string, KeySpec> Load()
        {
            using (var s = typeof(Store).Assembly.GetManifestResourceStream("keys.tsv"))
            using (var r = new StreamReader(s))
            {
                var all = new Dictionary<string, KeySpec>();
                string line;
                while ((line = r.ReadLine()) != null)
                {
                    if (line.Length == 0 || line[0] == '#') continue;
                    var f = line.Split('\t');
                    all[f[0]] = new KeySpec { Name = f[0], Dword = f[1] == "dword", Default = f[2], Values = f[3].Split('|') };
                }
                return all;
            }
        }

        public static KeySpec Spec(string name) => keys[name];

        /// Every setting in keys.tsv, in its order.
        public static IEnumerable<string> Names() => keys.Keys;

        /// The setting as one of its values; the default when unset or unknown.
        /// The input method compares names without case, so this does too.
        public static string Get(string name)
        {
            // Read as the input method reads it (wingosen_typing::capital_options).
            if (name == Capitals && Raw(KeyPath, OldLineStart) is int old && old == 1) return "1";
            var spec = keys[name];
            object raw;
            using (var k = Registry.CurrentUser.OpenSubKey(KeyPath))
                raw = k?.GetValue(name);
            if (spec.Dword ? !(raw is int) : !(raw is string)) raw = null;
            var text = raw == null ? null : Convert.ToString(raw);
            return spec.Values.FirstOrDefault(v => string.Equals(v, text, StringComparison.OrdinalIgnoreCase)) ?? spec.Default;
        }

        static object Raw(string path, string name)
        {
            using (var k = Registry.CurrentUser.OpenSubKey(path))
                return k?.GetValue(name, null, RegistryValueOptions.DoNotExpandEnvironmentNames);
        }

        static RegistryValueKind Kind(string path, string name)
        {
            using (var k = Registry.CurrentUser.OpenSubKey(path))
            {
                if (k == null || k.GetValue(name) == null) return RegistryValueKind.Unknown;
                return k.GetValueKind(name);
            }
        }

        /// One switch for capitals after a sentence and at the start of a
        /// line, as on Linux (ngosen/ngosen#1426).
        public const string Capitals = "AutoCapitalizeAfterPunctuation";
        // The second switch before; at 1 it still turns capitals on, as the
        // input method reads it, until the one switch is saved.
        const string OldLineStart = "CapitalizeStartOfText";

        /// The menu command for the one switch. The two setting names are
        /// the commands of an input method from before the merge, still
        /// loaded in apps opened before an upgrade: its menu shows two
        /// items, so each flips its own value (FlipOldCapital).
        public const string CapitalsCommand = "Capitals";

        public static bool IsOldCapital(string name) => name == Capitals || name == OldLineStart;

        /// Flips the value as the menu before the merge did (on only at 1)
        /// and returns whether running apps were told.
        public static bool FlipOldCapital(string name)
        {
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
                k.SetValue(name, Raw(KeyPath, name) is int v && v == 1 ? 0 : 1, RegistryValueKind.DWord);
            return Tsf.NotifySettingsChanged();
        }

        /// Saves one of the setting's values and returns what Undo needs.
        public static Saved Set(string name, string value)
        {
            var spec = keys[name];
            if (!spec.Values.Contains(value))
                throw new ArgumentException($"{name}: {value} is not one of its values");
            var saved = new Saved { Path = KeyPath, Name = name, Before = Raw(KeyPath, name), Kind = Kind(KeyPath, name) };
            // Kept as written, not read back: another writer may follow at once.
            saved.After = spec.Dword ? int.Parse(value) : value;
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                k.SetValue(name, saved.After, spec.Dword ? RegistryValueKind.DWord : RegistryValueKind.String);
                // The one switch alone decides from now on; Undo puts the
                // earlier value back with it, and is withdrawn if an older
                // input method's menu writes it again.
                if (name == Capitals)
                {
                    saved.Also = new Saved { Path = KeyPath, Name = OldLineStart, Before = Raw(KeyPath, OldLineStart), Kind = Kind(KeyPath, OldLineStart) };
                    k.DeleteValue(OldLineStart, false);
                }
            }
            saved.Applied = Tsf.NotifySettingsChanged();
            return saved;
        }

        const string DictionaryName = "DictionaryWords";

        /// The input method's MAX_DICTIONARY_WORDS: it reads no more.
        public const int MaxDictionaryWords = 10000;

        /// The input method's MAX_DICTIONARY_WORD_CHARS.
        public const int MaxDictionaryWordChars = 10;

        /// A word as the input method keeps it (dictionary_word): composed,
        /// lowercase, a-z and Vietnamese letters only, not too long; else null.
        public static string DictionaryWord(string raw)
        {
            string word;
            // Text with a lone surrogate cannot be normalized: not a word.
            try { word = raw.Trim().Normalize(System.Text.NormalizationForm.FormC).ToLowerInvariant(); }
            catch (ArgumentException) { return null; }
            if (word.Length == 0 || word.Length > MaxDictionaryWordChars) return null;
            return word.All(c => c >= 'a' && c <= 'z' || MacroRules.VietnameseLetters.IndexOf(c) >= 0) ? word : null;
        }

        /// Words EnableDictionary adds, one per entry, in the main key: they
        /// are not secret, so Start search types with them too.
        public static string[] GetDictionaryWords() => Raw(KeyPath, DictionaryName) as string[] ?? new string[0];

        /// Saves the added words and returns what Undo needs.
        public static Saved SetDictionaryWords(string[] words)
        {
            var saved = new Saved { Path = KeyPath, Name = DictionaryName, Before = Raw(KeyPath, DictionaryName), Kind = Kind(KeyPath, DictionaryName) };
            var kept = words.Where(w => w.Length > 0 && w.IndexOf('\0') < 0).ToArray();
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
                k.SetValue(DictionaryName, kept, RegistryValueKind.MultiString);
            saved.After = kept;
            saved.Applied = Tsf.NotifySettingsChanged();
            return saved;
        }

        /// The macro table as stored: lines of "abbreviation<TAB>text".
        public static string[] GetMacroLines() => Raw(MacrosPath, TableName) as string[] ?? new string[0];

        /// Saves the whole macro table and returns what Undo needs.
        public static Saved SetMacroLines(string[] lines)
        {
            var saved = new Saved { Path = MacrosPath, Name = TableName, Before = Raw(MacrosPath, TableName), Kind = Kind(MacrosPath, TableName) };
            // An empty string ends the list for whoever reads it: the lines
            // after it would be lost.
            var kept = lines.Where(l => l.Length > 0 && l.IndexOf('\0') < 0).ToArray();
            using (var k = OpenMacrosKey())
                k.SetValue(TableName, kept, RegistryValueKind.MultiString);
            saved.After = kept;
            saved.Applied = Tsf.NotifySettingsChanged();
            return saved;
        }

        /// Opens the macro key for writing, made or kept so that app
        /// containers cannot read it: it does not inherit the read the
        /// installer gives them on the parent key. Macros may hold addresses
        /// or account numbers; Start search then types without them.
        static RegistryKey OpenMacrosKey()
        {
            const RegistryRights rights = RegistryRights.ReadKey | RegistryRights.WriteKey | RegistryRights.ChangePermissions;
            var k = Registry.CurrentUser.OpenSubKey(MacrosPath, RegistryKeyPermissionCheck.ReadWriteSubTree, rights);
            if (k == null)
            {
                // Made with its own rules: a key that inherits app containers'
                // read for a moment can be opened by one in that moment.
                using (var parent = Registry.CurrentUser.CreateSubKey(KeyPath))
                    parent.CreateSubKey(MacrosPath.Substring(KeyPath.Length + 1), RegistryKeyPermissionCheck.ReadWriteSubTree,
                        PrivateRules()).Dispose();
                k = Registry.CurrentUser.OpenSubKey(MacrosPath, RegistryKeyPermissionCheck.ReadWriteSubTree, rights);
            }
            // A key made otherwise (by hand, or by an earlier build) gets the
            // same rules.
            var acl = k.GetAccessControl();
            var trusted = Trusted();
            var own = acl.AreAccessRulesProtected && acl.GetAccessRules(true, true, typeof(SecurityIdentifier))
                .Cast<RegistryAccessRule>()
                .All(r => r.AccessControlType == AccessControlType.Allow && trusted.Contains((SecurityIdentifier)r.IdentityReference));
            if (!own) k.SetAccessControl(PrivateRules());
            return k;
        }

        /// The only ones who may open the macro key: the user, the system and
        /// administrators. Not app containers of any kind, nor restricted
        /// (sandboxed) processes.
        static SecurityIdentifier[] Trusted() => new[]
        {
            WindowsIdentity.GetCurrent().User,
            new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null),
            new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null),
        };

        static RegistrySecurity PrivateRules()
        {
            var own = new RegistrySecurity();
            own.SetAccessRuleProtection(true, false);
            foreach (var sid in Trusted())
                own.AddAccessRule(new RegistryAccessRule(sid, RegistryRights.FullControl,
                    InheritanceFlags.ContainerInherit, PropagationFlags.None, AccessControlType.Allow));
            return own;
        }

        public static bool IsWriteError(Exception e) =>
            e is UnauthorizedAccessException || e is System.Security.SecurityException || e is System.IO.IOException;

        /// Puts back exactly what was there before a change, unset included.
        /// This Windows account, for names shared between its processes.
        public static string User => System.Security.Principal.WindowsIdentity.GetCurrent().User?.Value ?? "";

        /// Set by a save from the tray menu, so an open settings window shows it.
        public static string ChangedEvent => @"Local\NgoSen.SettingsChanged-" + User;

        /// Whether the value is still the one the save wrote: the tray menu
        /// may have saved another since.
        public static bool StillSaved(Saved saved)
        {
            if (saved.Also != null && !StillSaved(saved.Also)) return false;
            var now = Raw(saved.Path, saved.Name);
            if (now is string[] a && saved.After is string[] b) return a.SequenceEqual(b);
            return Equals(now, saved.After);
        }

        public static bool Undo(Saved saved)
        {
            if (saved.Also != null) Undo(saved.Also);
            using (var k = saved.Path == MacrosPath ? OpenMacrosKey() : Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                if (saved.Before == null) k.DeleteValue(saved.Name, false);
                else k.SetValue(saved.Name, saved.Before, saved.Kind);
            }
            return Tsf.NotifySettingsChanged();
        }
    }
}
