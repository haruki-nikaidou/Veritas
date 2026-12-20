//! A conversation's title: at first from its first message, then written
//! by the model.

/// The longest title taken from a message, in characters.
const MAX_TITLE_CHARS: usize = 60;
/// The longest title taken from the model's answer, in characters.
const MAX_WRITTEN_CHARS: usize = 80;
/// How much of each side of the first exchange the model reads.
const EXCHANGE_CHARS: usize = 4_000;

/// The instructions of the titling model call.
pub const INSTRUCTIONS: &str = "You name a conversation between a family member and their \
home agent for a list of conversations. Answer with the title only: a few words, at most \
eight, in the conversation's language, saying what it is about. No quotes, no Markdown, no \
ending punctuation.";

/// The title of a conversation starting with `text`: its first non-blank
/// line, trimmed, at most 60 characters.
pub fn from_text(text: &str) -> String {
    cut(
        text.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default(),
        MAX_TITLE_CHARS,
    )
}

/// `text`'s first `max` characters, without trailing white space.
fn cut(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The conversation's first exchange, the member's `text` and the agent's
/// `reply`, as the titling model reads it.
pub fn first_exchange(text: &str, reply: &str) -> String {
    format!(
        "Member: {}\nAssistant: {}",
        cut(text, EXCHANGE_CHARS),
        cut(reply, EXCHANGE_CHARS)
    )
}

/// What the titling model reads: the summary of the conversation's earlier
/// part, if any, and the conversation's lines.
pub fn prompt(summary: Option<&str>, conversation: &str) -> String {
    match summary {
        Some(summary) => {
            format!(
                "Summary of the earlier conversation:\n{summary}\n\nConversation:\n{conversation}"
            )
        }
        None => format!("Conversation:\n{conversation}"),
    }
}

/// The title in the titling model's `answer`: its first non-blank line
/// without a `Title:` label, Markdown marks, quotes around it or a final
/// full stop, at most 80 characters. `None` when nothing is left.
pub fn from_answer(answer: &str) -> Option<String> {
    let dressing = |c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '*' | '_' | '`' | '「' | '」' | '“' | '”')
    };
    let line = answer
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let line = line.trim_start_matches('#');
    let line = match line.split_once(':') {
        Some((label, rest)) if label.trim_matches(dressing).eq_ignore_ascii_case("title") => rest,
        _ => line,
    };
    let line = line
        .trim_start_matches(dressing)
        .trim_end_matches(|c| dressing(c) || matches!(c, '.' | '。'));
    let title = cut(line, MAX_WRITTEN_CHARS);
    (!title.is_empty()).then_some(title)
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

    #[test]
    fn a_written_title_loses_its_dressing() {
        assert_eq!(
            from_answer("\n**Title:** \"Tidying the NAS shares.\"\nMore."),
            Some("Tidying the NAS shares".into())
        );
        assert_eq!(from_answer("# 「NASの整理」。"), Some("NASの整理".into()));
        // A colon that is not a label stays.
        assert_eq!(
            from_answer("Backups: weekly plan"),
            Some("Backups: weekly plan".into())
        );
        assert_eq!(from_answer(&"a".repeat(100)).map(|t| t.len()), Some(80));
        assert_eq!(from_answer(" \n \"\" "), None);
    }
}
