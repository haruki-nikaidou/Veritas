//! Names, cover images and the text of metadata providers.

use crate::entities::db::title::CoverType;

/// `name` as names are compared: in lower case, letters and digits only.
pub fn normalize(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

/// `text` for use inside a `LIKE` pattern, matching itself only.
pub fn escape_like(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// The first `limit` characters of `text`.
pub fn clip(text: &str, limit: usize) -> &str {
    match text.char_indices().nth(limit) {
        Some((end, _)) => text.get(..end).unwrap_or(text),
        None => text,
    }
}

/// The reference of the only candidate one of whose names equals `name`,
/// as [`normalize`]d; `None` when none or several do. A candidate is a
/// reference and its names.
pub fn pick_exact<'a>(name: &str, candidates: &'a [(String, Vec<String>)]) -> Option<&'a str> {
    let name = normalize(name);
    if name.is_empty() {
        return None;
    }
    let mut equal = candidates
        .iter()
        .filter(|(_, names)| names.iter().any(|other| normalize(other) == name));
    let (reference, _) = equal.next()?;
    match equal.next() {
        Some(_) => None,
        None => Some(reference),
    }
}

/// The format of the image `data`, by its first bytes; `None` when it is
/// none a cover may have.
pub fn sniff_image(data: &[u8]) -> Option<CoverType> {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(CoverType::Jpeg)
    } else if data.starts_with(b"\x89PNG\r\n\x1A\n") {
        Some(CoverType::Png)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP".as_slice()) {
        Some(CoverType::Webp)
    } else {
        None
    }
}

/// `text` with each of AniDB's links, `https://anidb.net/ch1 [Label]`, as
/// its label.
pub fn clean_anidb_text(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("http") {
        let (before, link) = rest.split_at(start);
        cleaned.push_str(before);
        match anidb_link(link) {
            Some((label, after)) => {
                cleaned.push_str(label);
                rest = after;
            }
            None => {
                let (word, after) = link.split_at("http".len());
                cleaned.push_str(word);
                rest = after;
            }
        }
    }
    cleaned.push_str(rest);
    cleaned
}

/// The label of the AniDB link `text` starts with, and what follows it.
fn anidb_link(text: &str) -> Option<(&str, &str)> {
    let address = text
        .strip_prefix("https://anidb.net/")
        .or_else(|| text.strip_prefix("http://anidb.net/"))?;
    let (_, rest) = address.split_at(address.find(char::is_whitespace)?);
    rest.strip_prefix(" [")?.split_once(']')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared_by_letters_and_digits() {
        assert_eq!(
            normalize("Sousou no Frieren!"),
            normalize("sousou no frieren")
        );
        assert_eq!(normalize("葬送のフリーレン 2"), "葬送のフリーレン2");
        assert_eq!(normalize("!?"), "");
    }

    #[test]
    fn a_pattern_matches_what_was_typed() {
        assert_eq!(escape_like(r"100%_\"), r"100\%\_\\");
        assert_eq!(escape_like("天秤"), "天秤");
    }

    #[test]
    fn text_is_clipped_by_characters() {
        assert_eq!(clip("天秤座", 2), "天秤");
        assert_eq!(clip("天秤", 2), "天秤");
        assert_eq!(clip("", 2), "");
    }

    #[test]
    fn only_a_single_equal_name_is_a_match() {
        let candidate = |reference: &str, names: &[&str]| {
            (
                reference.to_owned(),
                names.iter().map(|name| (*name).to_owned()).collect(),
            )
        };
        let candidates = [
            candidate("movie/1", &["Tenbin", "天秤"]),
            candidate("movie/2", &["Tenbin II", "天秤"]),
            candidate("tv/3", &["???", "Other"]),
        ];
        assert_eq!(pick_exact("tenbin", &candidates), Some("movie/1"));
        assert_eq!(pick_exact("天秤", &candidates), None);
        assert_eq!(pick_exact("Tenbin III", &candidates), None);
        assert_eq!(pick_exact("!", &candidates), None);
    }

    #[test]
    fn images_are_known_by_their_first_bytes() {
        assert_eq!(sniff_image(b"\xFF\xD8\xFF\xE0rest"), Some(CoverType::Jpeg));
        assert_eq!(sniff_image(b"\x89PNG\r\n\x1A\nrest"), Some(CoverType::Png));
        assert_eq!(sniff_image(b"RIFF\0\0\0\0WEBPVP8 "), Some(CoverType::Webp));
        assert_eq!(sniff_image(b"RIFF\0\0\0\0WAVEfmt "), None);
        assert_eq!(sniff_image(b"RIFF"), None);
        assert_eq!(sniff_image(b"plain text"), None);
    }

    #[test]
    fn anidb_links_become_their_labels() {
        assert_eq!(
            clean_anidb_text(
                "Elf http://anidb.net/ch1 [Frieren] met https://anidb.net/character/2 [Himmel]."
            ),
            "Elf Frieren met Himmel."
        );
        for kept in [
            "see https://example.com [here]",
            "https://anidb.net/ch1",
            "https://anidb.net/ch1 without a label",
            "https://anidb.net/ch1 [open",
        ] {
            assert_eq!(clean_anidb_text(kept), kept);
        }
    }
}
