//! What both formats are read from: bytes, lines and times.

use crate::Error;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::borrow::Cow;
use std::time::Duration;

/// The latest time read or written: 10 000 hours. A later one is a mistake,
/// and could not be computed with safely.
pub(crate) const MAX_MS: u64 = 10_000 * 3_600_000;

/// How much of a line a warning quotes, in characters.
const MAX_QUOTED: usize = 80;

/// `bytes` as text without its byte order mark: UTF-16 when the mark says
/// so, else UTF-8.
pub(crate) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    let utf16 = |body: &[u8], unit: fn([u8; 2]) -> u16| {
        let (units, rest) = body.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(Error::Encoding);
        }
        char::decode_utf16(units.iter().map(|pair| unit(*pair)))
            .collect::<Result<String, _>>()
            .map(Cow::Owned)
            .map_err(|_| Error::Encoding)
    };
    if let Some(body) = bytes.strip_prefix(b"\xff\xfe") {
        return utf16(body, u16::from_le_bytes);
    }
    if let Some(body) = bytes.strip_prefix(b"\xfe\xff") {
        return utf16(body, u16::from_be_bytes);
    }
    std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
        .map(Cow::Borrowed)
        .map_err(|_| Error::Encoding)
}

/// The lines of `text`, whichever of LF, CRLF and CR ends each. A text that
/// ends with a line break has an empty last line.
pub(crate) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split("\r\n").flat_map(|part| part.split(['\n', '\r']))
}

pub(crate) fn has_line_break(text: &str) -> bool {
    text.contains(['\n', '\r'])
}

/// `text` as a warning quotes it.
pub(crate) fn quoted(text: &str) -> String {
    match text.char_indices().nth(MAX_QUOTED) {
        Some((end, _)) => format!("`{}…`", &text[..end]),
        None => format!("`{text}`"),
    }
}

/// `time` in milliseconds; `None` past [`MAX_MS`].
pub(crate) fn millis(time: Duration) -> Option<u64> {
    u64::try_from(time.as_millis())
        .ok()
        .filter(|ms| *ms <= MAX_MS)
}

/// Read a time in milliseconds from any number, rounded: a program that
/// stretches times makes fractions of them.
pub(crate) fn deserialize_ms<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let ms = f64::deserialize(deserializer)?.round();
    if (0.0..=MAX_MS as f64).contains(&ms) {
        Ok(ms as u64)
    } else {
        Err(D::Error::custom(format!(
            "{ms} is no time: it is from 0 to {MAX_MS} milliseconds"
        )))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_says_the_encoding() {
        let text = "[Events] é 𝄞";
        let utf16 = |mark: &[u8], unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
            let units = text.encode_utf16().flat_map(unit);
            mark.iter().copied().chain(units).collect()
        };
        assert_eq!(decode(text.as_bytes()).unwrap(), text);
        assert_eq!(decode(format!("\u{feff}{text}").as_bytes()).unwrap(), text);
        assert_eq!(decode(&utf16(b"\xff\xfe", u16::to_le_bytes)).unwrap(), text);
        assert_eq!(decode(&utf16(b"\xfe\xff", u16::to_be_bytes)).unwrap(), text);
    }

    #[test]
    fn any_other_encoding_is_refused() {
        // Shift_JIS, UTF-16 cut in the middle of a unit, a lone surrogate.
        for bytes in [
            b"\x82\xa0".as_slice(),
            b"\xff\xfeA\x00B",
            b"\xff\xfe\x00\xd8",
        ] {
            assert!(matches!(decode(bytes), Err(Error::Encoding)), "{bytes:?}");
        }
    }

    #[test]
    fn every_line_ending_ends_one_line() {
        let read: Vec<&str> = lines("a\r\nb\rc\n\nd\r\n").collect();
        assert_eq!(read, ["a", "b", "c", "", "d", ""]);
    }
}
