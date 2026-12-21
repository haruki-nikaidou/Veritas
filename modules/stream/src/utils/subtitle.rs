//! Subtitle files as the player reads them: WebVTT is kept as it is, ASS
//! is converted to WebVTT (text only: styles, positions and drawings are
//! dropped).

use std::fmt::Write as _;

/// The fields of an ASS `Dialogue:` line when the `[Events]` section has
/// no `Format:` line.
const DEFAULT_FORMAT: [&str; 10] = [
    "Layer", "Start", "End", "Style", "Name", "MarginL", "MarginR", "MarginV", "Effect", "Text",
];

/// The file `filename` holding `data` as WebVTT; the error is the code of
/// [`Error::Subtitle`](crate::error::Error::Subtitle): `subtitle_extension`
/// for a file that is neither `.vtt` nor `.ass`, `subtitle_not_utf8`,
/// `subtitle_not_webvtt` for a `.vtt` without its header,
/// `subtitle_no_dialogue` for an `.ass` without a cue.
pub fn to_webvtt(filename: &str, data: &[u8]) -> Result<String, &'static str> {
    let extension = filename
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    if extension != "vtt" && extension != "ass" {
        return Err("subtitle_extension");
    }
    let text = std::str::from_utf8(data).map_err(|_| "subtitle_not_utf8")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if extension == "vtt" {
        return if text.starts_with("WEBVTT") {
            Ok(text.to_owned())
        } else {
            Err("subtitle_not_webvtt")
        };
    }
    let cues = ass_cues(text);
    if cues.is_empty() {
        return Err("subtitle_no_dialogue");
    }
    let mut vtt = String::from("WEBVTT\n\n");
    for cue in cues {
        let _ = write!(
            vtt,
            "{} --> {}\n{}\n\n",
            timestamp(cue.start_ms),
            timestamp(cue.end_ms),
            cue.text
        );
    }
    Ok(vtt)
}

/// A cue: what is shown from `start_ms` to `end_ms`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cue {
    start_ms: u64,
    end_ms: u64,
    text: String,
}

/// The cues of the `[Events]` section of an ASS file, by start.
fn ass_cues(text: &str) -> Vec<Cue> {
    let mut in_events = false;
    let mut format: Vec<String> = DEFAULT_FORMAT.iter().map(|&name| name.to_owned()).collect();
    let mut cues = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_events = line.eq_ignore_ascii_case("[events]");
            continue;
        }
        if !in_events {
            continue;
        }
        if let Some(fields) = line.strip_prefix("Format:") {
            format = fields
                .split(',')
                .map(|name| name.trim().to_owned())
                .collect();
        } else if let Some(fields) = line.strip_prefix("Dialogue:")
            && let Some(cue) = dialogue(&format, fields)
        {
            cues.push(cue);
        }
    }
    cues.sort_by_key(|cue| cue.start_ms);
    cues
}

/// The cue of a `Dialogue:` line whose fields follow `format`; `None` for
/// one with unreadable times, an end not after its start, a drawing or no
/// text.
fn dialogue(format: &[String], fields: &str) -> Option<Cue> {
    let values: Vec<&str> = fields.splitn(format.len(), ',').collect();
    let field = |name: &str| {
        format
            .iter()
            .position(|field| field.eq_ignore_ascii_case(name))
            .and_then(|index| values.get(index).copied())
    };
    let start_ms = ass_time(field("Start")?)?;
    let end_ms = ass_time(field("End")?)?;
    if end_ms <= start_ms {
        return None;
    }
    let raw = field("Text")?;
    if is_drawing(raw) {
        return None;
    }
    let text = cue_text(raw);
    if text.is_empty() {
        return None;
    }
    Some(Cue {
        start_ms,
        end_ms,
        text,
    })
}

/// An ASS time, `H:MM:SS.cc`, in milliseconds.
fn ass_time(text: &str) -> Option<u64> {
    let mut parts = text.trim().split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let seconds = parts.next()?;
    if parts.next().is_some() || minutes >= 60 {
        return None;
    }
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let whole: u64 = whole.parse().ok()?;
    if whole >= 60 || fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let fraction_ms: u64 = format!("{fraction:0<3}").parse().ok()?;
    hours
        .checked_mul(3_600_000)?
        .checked_add(minutes.checked_mul(60_000)?)?
        .checked_add(whole.checked_mul(1000)?)?
        .checked_add(fraction_ms)
}

/// Whether an override block of `text` turns on drawing mode: `\p`
/// followed by a digit other than 0.
fn is_drawing(text: &str) -> bool {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = rest.get(open.saturating_add(1)..).unwrap_or_default();
        let Some(close) = after.find('}') else {
            return false;
        };
        let block = after.get(..close).unwrap_or_default();
        let mut tags = block.match_indices("\\p");
        if tags.any(|(at, _)| {
            block
                .as_bytes()
                .get(at.saturating_add(2))
                .is_some_and(|byte| byte.is_ascii_digit() && *byte != b'0')
        }) {
            return true;
        }
        rest = after.get(close.saturating_add(1)..).unwrap_or_default();
    }
    false
}

/// The text of a cue: override blocks removed, `\N` and `\n` as line
/// breaks, `\h` as a space, lines trimmed and empty ones dropped, and the
/// characters WebVTT reads as markup escaped.
fn cue_text(raw: &str) -> String {
    let mut plain = String::with_capacity(raw.len());
    let mut depth = 0_u32;
    for c in raw.chars() {
        match c {
            '{' => depth = depth.saturating_add(1),
            '}' if depth > 0 => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            _ => plain.push(c),
        }
    }
    let plain = plain
        .replace("\\N", "\n")
        .replace("\\n", "\n")
        .replace("\\h", " ");
    plain
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `ms` as a WebVTT timestamp, `HH:MM:SS.mmm`.
fn timestamp(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const ASS: &str = "\u{feff}[Script Info]\nTitle: x\n\n[V4+ Styles]\nFormat: Name, Fontname\nStyle: Default,Arial\n\n[Events]\n\
        Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
        Dialogue: 0,1:02:03.45,1:02:05.00,Default,,0,0,0,,a, b <c> & d\n\
        Comment: 0,0:00:00.00,0:00:09.00,Default,,0,0,0,,not shown\n\
        Dialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,{\\an8\\b1}Hello, world\\Nsecond line\n\
        Dialogue: 0,0:00:04.00,0:00:05.00,Default,,0,0,0,,{\\p1}m 0 0 l 100 0 100 100{\\p0}\n\
        Dialogue: 0,0:00:06.00,0:00:05.00,Default,,0,0,0,,backwards\n\
        Dialogue: 0,0:00:07.00,0:00:08.00,Default,,0,0,0,,{\\pos(1,2)}\\h\n";

    #[test]
    fn an_ass_file_becomes_webvtt() {
        assert_eq!(
            to_webvtt("Episode 1.ASS", ASS.as_bytes()).unwrap(),
            "WEBVTT\n\n\
             00:00:01.500 --> 00:00:03.000\nHello, world\nsecond line\n\n\
             01:02:03.450 --> 01:02:05.000\na, b &lt;c&gt; &amp; d\n\n"
        );
    }

    #[test]
    fn a_webvtt_file_is_kept() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nhi\n";
        assert_eq!(to_webvtt("a.vtt", vtt.as_bytes()).unwrap(), vtt);
        assert_eq!(
            to_webvtt("a.vtt", b"1\n00:00:01,000"),
            Err("subtitle_not_webvtt")
        );
    }

    #[test]
    fn unusable_files_are_refused_with_their_reason() {
        assert_eq!(to_webvtt("a.srt", b"1"), Err("subtitle_extension"));
        assert_eq!(to_webvtt("vtt", b"WEBVTT"), Err("subtitle_extension"));
        assert_eq!(to_webvtt("a.ass", b"\xff\xfe"), Err("subtitle_not_utf8"));
        assert_eq!(
            to_webvtt(
                "a.ass",
                b"[Events]\nComment: 0,0:00:00.00,0:00:01.00,,,0,0,0,,x\n"
            ),
            Err("subtitle_no_dialogue")
        );
    }

    #[test]
    fn ass_times_are_read_to_the_millisecond() {
        assert_eq!(ass_time("0:00:01.50"), Some(1500));
        assert_eq!(ass_time("1:02:03.45"), Some(3_723_450));
        assert_eq!(ass_time("0:00:01"), Some(1000));
        assert_eq!(ass_time("0:61:00.00"), None);
        assert_eq!(ass_time("x"), None);
        assert_eq!(timestamp(3_723_450), "01:02:03.450");
    }
}
