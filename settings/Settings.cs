using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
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
        public string Name;
        public object Before;
    }

    /// Reads and writes HKCU\Software\wingosen. Every write tells the running
    /// input method to read its settings again.
    static class Store
    {
        const string KeyPath = @"Software\wingosen";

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
            var raw = Raw(name);
            if (spec.Dword ? !(raw is int) : !(raw is string)) raw = null;
            var text = raw == null ? null : Convert.ToString(raw);
            return spec.Values.FirstOrDefault(v => string.Equals(v, text, StringComparison.OrdinalIgnoreCase)) ?? spec.Default;
        }

        static object Raw(string name)
        {
            using (var k = Registry.CurrentUser.OpenSubKey(KeyPath))
                return k?.GetValue(name);
        }

        /// Saves one of the setting's values and returns what Undo needs.
        public static Saved Set(string name, string value)
        {
            var spec = keys[name];
            if (!spec.Values.Contains(value))
                throw new ArgumentException($"{name}: {value} is not one of its values");
            var saved = new Saved { Name = name, Before = Raw(name) };
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                if (spec.Dword) k.SetValue(name, int.Parse(value), RegistryValueKind.DWord);
                else k.SetValue(name, value, RegistryValueKind.String);
            }
            Tsf.NotifySettingsChanged();
            return saved;
        }

        /// Puts back exactly what was there before a change, unset included.
        public static void Undo(Saved saved)
        {
            using (var k = Registry.CurrentUser.CreateSubKey(KeyPath))
            {
                if (saved.Before == null) k.DeleteValue(saved.Name, false);
                else if (saved.Before is int i) k.SetValue(saved.Name, i, RegistryValueKind.DWord);
                else k.SetValue(saved.Name, Convert.ToString(saved.Before), RegistryValueKind.String);
            }
            Tsf.NotifySettingsChanged();
        }
    }
}
