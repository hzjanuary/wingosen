using System;
using System.Linq;

namespace NgoSen.Settings
{
    /// What an added word may be: the input method's rules
    /// (crates/wingosen-typing/src/lists.rs); a Linux test checks the
    /// constants match it.
    static class WordRules
    {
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
    }
}
