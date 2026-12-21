using System;

namespace NgoSen.Settings
{
    /// How many fewer keys the Gõ nhanh settings take than typing in full, in
    /// percent of all keys: the table the Linux settings use
    /// (settings-gui/core/key_savings.py in ngosen/ngosen), averaged over
    /// Vietnamese articles, posts, chats and subtitles. Settings overlap, so
    /// totals are looked up rather than added.
    static class KeySavings
    {
        // By the key that types ư, then finals * 2 + onsets. Brackets type all w does.
        static readonly int[] none = { 0, 3, 3, 5 }, w = { 1, 3, 4, 6 }, brackets = { 2, 5, 5, 8 };

        /// Short typing is for these two, and the savings were measured for them only.
        public static bool HasShortTyping(string method) => method == "Telex" || method == "VNI";

        public static int Percent(Func<string, string> value)
        {
            var row = value("BracketTransform") != "disabled" ? brackets : value("W2U") != "disabled" ? w : none;
            return row[(value("ShortFinals") == "1" ? 2 : 0) + (value("ShortOnsets") == "1" ? 1 : 0)];
        }
    }
}
