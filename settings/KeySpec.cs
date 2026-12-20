using System.Collections.Generic;
using System.IO;

namespace NgoSen.Settings
{
    /// One setting from keys.tsv, the table the input method follows too.
    sealed class KeySpec
    {
        public string Name;
        public bool Dword;
        public string Default;
        public string[] Values;

        /// The table's settings, in its order.
        public static List<KeySpec> Parse(TextReader r)
        {
            var all = new List<KeySpec>();
            string line;
            while ((line = r.ReadLine()) != null)
            {
                if (line.Length == 0 || line[0] == '#') continue;
                var f = line.Split('\t');
                all.Add(new KeySpec { Name = f[0], Dword = f[1] == "dword", Default = f[2], Values = f[3].Split('|') });
            }
            return all;
        }
    }
}
