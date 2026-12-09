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
        public RegistryValueKind Kind;
        // False when running apps were not told: they keep the old settings.
        public bool Applied;
    }

    /// Reads and writes HKCU\Software\wingosen. Every write tells the running
    /// input method to read its settings again.
    static class Store
    {
        const string KeyPath = @"Software\wingosen";
        // The macro table: its own key, which app containers may not read.
        const string MacrosPath = KeyPath + @"\Macros";
        const string TableName = "Table";
        // ALL APPLICATION PACKAGES: the installer lets it read KeyPath.
        static readonly SecurityIdentifier AppPackages = new SecurityIdentifier("S-1-15-2-1");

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

        /// The setting as one of its values; the default when unset or unknown.
        /// The input method compares names without case, so this does too.
        public static string Get(string name)
        {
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

        /// Saves one of the setting's values and returns what Undo needs.
        public static Saved Set(string name, string value)
        {
            var spec = keys[name];
            if (!spec.Values.Contains(value))
                throw new ArgumentException($"{name}: {value} is not one of its values");
            var saved = new Saved { Path = KeyPath, Name = name, Before = Raw(KeyPath, name), Kind = Kind(KeyPath, name) };
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                if (spec.Dword) k.SetValue(name, int.Parse(value), RegistryValueKind.DWord);
                else k.SetValue(name, value, RegistryValueKind.String);
            }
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
                        PrivateRules(parent)).Dispose();
                k = Registry.CurrentUser.OpenSubKey(MacrosPath, RegistryKeyPermissionCheck.ReadWriteSubTree, rights);
            }
            // A key made otherwise (by hand, or by an earlier build) is fixed here.
            var acl = k.GetAccessControl();
            if (!acl.AreAccessRulesProtected)
            {
                // Keeps the inherited rules as its own, then drops the one below.
                acl.SetAccessRuleProtection(true, true);
                k.SetAccessControl(acl);
                acl = k.GetAccessControl();
            }
            if (acl.GetAccessRules(true, true, typeof(SecurityIdentifier)).Cast<RegistryAccessRule>().Any(r => r.IdentityReference.Equals(AppPackages)))
            {
                acl.PurgeAccessRules(AppPackages);
                k.SetAccessControl(acl);
            }
            return k;
        }

        /// The rules the parent passes to its subkeys, less app containers'
        /// read, held by the key itself.
        static RegistrySecurity PrivateRules(RegistryKey parent)
        {
            var own = new RegistrySecurity();
            own.SetAccessRuleProtection(true, false);
            var creatorOwner = new SecurityIdentifier(WellKnownSidType.CreatorOwnerSid, null);
            foreach (RegistryAccessRule r in parent.GetAccessControl().GetAccessRules(true, true, typeof(SecurityIdentifier)))
            {
                if ((r.InheritanceFlags & InheritanceFlags.ContainerInherit) == 0) continue;
                if (r.IdentityReference.Equals(AppPackages) || r.IdentityReference.Equals(creatorOwner)) continue;
                own.AddAccessRule(new RegistryAccessRule(r.IdentityReference, r.RegistryRights, r.InheritanceFlags,
                    PropagationFlags.None, r.AccessControlType));
            }
            own.AddAccessRule(new RegistryAccessRule(WindowsIdentity.GetCurrent().User, RegistryRights.FullControl,
                InheritanceFlags.ContainerInherit, PropagationFlags.None, AccessControlType.Allow));
            return own;
        }

        public static bool IsWriteError(Exception e) =>
            e is UnauthorizedAccessException || e is System.Security.SecurityException || e is System.IO.IOException;

        /// Puts back exactly what was there before a change, unset included.
        public static bool Undo(Saved saved)
        {
            using (var k = saved.Path == MacrosPath ? OpenMacrosKey() : Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                if (saved.Before == null) k.DeleteValue(saved.Name, false);
                else k.SetValue(saved.Name, saved.Before, saved.Kind);
            }
            return Tsf.NotifySettingsChanged();
        }
    }
}
