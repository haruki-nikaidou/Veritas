//! `ILIKE` patterns for a keyword search.

/// The most words a search matches on.
const MAX_WORDS: usize = 8;

/// The patterns that match each of `query`'s whitespace-separated words
/// anywhere, at most 8: `\`, `%` and `_` escaped, wrapped in `%`.
pub fn word_patterns(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .take(MAX_WORDS)
        .map(|word| {
            let mut pattern = String::with_capacity(word.len().saturating_add(2));
            pattern.push('%');
            for c in word.chars() {
                if matches!(c, '\\' | '%' | '_') {
                    pattern.push('\\');
                }
                pattern.push(c);
            }
            pattern.push('%');
            pattern
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards_in_a_word_match_themselves() {
        assert_eq!(
            word_patterns("  50% off_peak a\\b "),
            ["%50\\%%", "%off\\_peak%", "%a\\\\b%"]
        );
    }

    #[test]
    fn at_most_eight_words_count() {
        assert_eq!(word_patterns("a b c d e f g h i j").len(), 8);
        assert!(word_patterns("   ").is_empty());
    }
}
