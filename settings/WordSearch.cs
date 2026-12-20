namespace NgoSen.Settings
{
    /// Finding a word in a list as a person types it.
    static class WordSearch
    {
        // The older tone placement, and the one learned words are stored with.
        static readonly string[] Older = { "òa", "óa", "ỏa", "õa", "ọa", "òe", "óe", "ỏe", "õe", "ọe", "ùy", "úy", "ủy", "ũy", "ụy" };
        static readonly string[] Newer = { "oà", "oá", "oả", "oã", "oạ", "oè", "oé", "oẻ", "oẽ", "oẹ", "uỳ", "uý", "uỷ", "uỹ", "uỵ" };

        /// The same text for every way of writing it: capitals, marks typed
        /// apart from their letter, either tone placement.
        public static string Fold(string text)
        {
            // Half of a surrogate pair has no normal form.
            try { text = text.Normalize(); }
            catch (System.ArgumentException) { }
            text = text.Trim().ToLowerInvariant();
            for (var i = 0; i < Older.Length; i++) text = text.Replace(Older[i], Newer[i]);
            return text;
        }
    }
}
