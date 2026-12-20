//! A conversation's title, from its first message.

/// The longest title taken from a message, in characters.
const MAX_TITLE_CHARS: usize = 60;

/// The title of a conversation starting with `text`: its first non-blank
/// line, trimmed, at most 60 characters.
pub fn from_text(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .take(MAX_TITLE_CHARS)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_the_first_line_cut_short() {
        assert_eq!(
            from_text("\n  List my torrents  \nplease"),
            "List my torrents"
        );
        assert_eq!(from_text(&"あ".repeat(80)).chars().count(), 60);
        assert_eq!(from_text("   "), "");
    }
}
