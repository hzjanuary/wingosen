using System;

namespace NgoSen.Settings
{
    /// What the tray program's update check found (crates/ngosen-tray/src/update.rs).
    static class UpdateInfo
    {
        const string Release = "https://github.com/ngosen/wingosen/releases/tag/v";

        /// Three dot-separated numbers and nothing else, as the tray reads them.
        public static Version Parse(string s)
        {
            if (string.IsNullOrEmpty(s)) return null;
            var parts = s.Split('.');
            if (parts.Length != 3) return null;
            var n = new int[3];
            for (int i = 0; i < 3; i++)
            {
                var p = parts[i];
                if (p.Length == 0 || p.Length > 5) return null;
                foreach (var c in p) if (c < '0' || c > '9') return null;
                n[i] = int.Parse(p);
                if (n[i] > ushort.MaxValue) return null;
            }
            return new Version(n[0], n[1], n[2]);
        }

        /// The release to offer: `latest` when it is newer than `running`.
        public static Version Newer(string latest, string running)
        {
            var l = Parse(latest);
            var r = Parse(running);
            return l != null && r != null && l > r ? l : null;
        }

        /// The release page, built from the numbers alone: HKCU is writable
        /// by any program.
        public static string Page(Version v) => $"{Release}{v.Major}.{v.Minor}.{v.Build}";
    }
}
