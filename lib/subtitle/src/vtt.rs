//! WebVTT files.

use crate::source::{MAX_MS, decode, deserialize_ms, has_line_break, lines, millis, quoted};
use crate::{Error, refused};
use fasrt::vtt::{Block, Parser, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::time::Duration;

/// What a cue's time line has, and no other line may.
const ARROW: &str = "-->";
/// The first words of the blocks that are no cue.
const NOTE: &str = "NOTE";
const STYLE: &str = "STYLE";
const REGION: &str = "REGION";

/// A WebVTT file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WebVttSubtitle {
    /// The CSS of each `STYLE` block.
    pub styles: Vec<String>,
    /// The areas of the picture that cues name as their `region`.
    pub regions: Vec<WebVttRegion>,
    /// The cues, in the order of the file.
    pub cues: Vec<WebVttCue>,
    /// What parsing left out of the file. Not written.
    pub warnings: Vec<String>,
}

/// A cue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WebVttCue {
    /// The line above its times, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Milliseconds.
    #[serde(deserialize_with = "deserialize_ms")]
    pub start_ms: u64,
    /// Milliseconds.
    #[serde(deserialize_with = "deserialize_ms")]
    pub end_ms: u64,
    #[serde(default)]
    pub settings: WebVttCueSettings,
    /// The raw text: lines without a blank one, tags such as `<i>`, and `&`
    /// and `<` written as `&amp;` and `&lt;`.
    pub text: String,
}

/// Where a cue is shown, each setting as the file writes it; one left out
/// is the player's default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WebVttCueSettings {
    /// `rl` or `lr`: the text runs down, its lines leftwards or rightwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<String>,
    /// How far down: `0%` is the top, `-1` the last line. May end with
    /// `,start`, `,center` or `,end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// How far right: `50%`. May end with `,line-left`, `,center` or
    /// `,line-right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// How wide: `80%`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// `start`, `center`, `end`, `left` or `right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// The `id` of a region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

/// A `REGION` block, each setting as the file writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WebVttRegion {
    /// What cues name it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// `40%`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    /// How many lines it is high: `3`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<String>,
    /// The point of the region put on the `viewportanchor`: `0%,100%`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regionanchor: Option<String>,
    /// The point of the picture it is put on: `10%,90%`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewportanchor: Option<String>,
    /// `up`: new lines push the earlier ones up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll: Option<String>,
}

/// One setting of a `T`, written `name:value`.
struct Setting<T> {
    name: &'static str,
    get: fn(&T) -> &Option<String>,
    get_mut: fn(&mut T) -> &mut Option<String>,
    is_valid: fn(&str) -> bool,
    /// What a valid value is, for who wrote another.
    form: &'static str,
}

/// The [`Setting`] of the field `$name`.
macro_rules! setting {
    ($name:ident, $is_valid:expr, $form:expr) => {
        Setting {
            name: stringify!($name),
            get: |settings| &settings.$name,
            get_mut: |settings| &mut settings.$name,
            is_valid: $is_valid,
            form: $form,
        }
    };
}

const CUE_SETTINGS: [Setting<WebVttCueSettings>; 6] = [
    setting!(vertical, |value| matches!(value, "rl" | "lr"), "rl or lr"),
    setting!(
        line,
        |value| {
            let value = without_alignment(value, &["start", "center", "end"]);
            is_percentage(value) || is_number(value.strip_prefix('-').unwrap_or(value))
        },
        "a percentage such as 0% or a line such as -1, then optionally ,start ,center or ,end"
    ),
    setting!(
        position,
        |value| is_percentage(without_alignment(
            value,
            &["line-left", "center", "line-right"]
        )),
        "a percentage such as 50%, then optionally ,line-left ,center or ,line-right"
    ),
    setting!(size, is_percentage, "a percentage such as 80%"),
    setting!(
        align,
        |value| matches!(value, "start" | "center" | "end" | "left" | "right"),
        "start, center, end, left or right"
    ),
    setting!(region, is_id, "the id of a region, without spaces"),
];

const REGION_SETTINGS: [Setting<WebVttRegion>; 6] = [
    setting!(id, is_id, "a name without spaces"),
    setting!(width, is_percentage, "a percentage such as 40%"),
    setting!(lines, is_number, "a number of lines"),
    setting!(regionanchor, is_point, "two percentages such as 0%,100%"),
    setting!(viewportanchor, is_point, "two percentages such as 0%,100%"),
    setting!(scroll, |value| value == "up", "up"),
];

fn is_id(value: &str) -> bool {
    !value.is_empty() && !value.contains(char::is_whitespace) && !value.contains(ARROW)
}

fn is_number(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_percentage(value: &str) -> bool {
    value.strip_suffix('%').is_some_and(|value| {
        value.starts_with(|first: char| first.is_ascii_digit())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
            && value.parse::<f64>().is_ok_and(|value| value <= 100.0)
    })
}

fn is_point(value: &str) -> bool {
    value
        .split_once(',')
        .is_some_and(|(x, y)| is_percentage(x) && is_percentage(y))
}

/// `value` before its `,<alignment>`, when that is one of `alignments`.
fn without_alignment<'a>(value: &'a str, alignments: &[&str]) -> &'a str {
    match value.split_once(',') {
        Some((value, alignment)) if alignments.contains(&alignment) => value,
        _ => value,
    }
}

/// Set the setting `token` writes, `name:value`; whether it is a valid one
/// not set before.
fn set<T>(settings: &[Setting<T>], target: &mut T, token: &str) -> bool {
    let Some((name, value)) = token.split_once(':') else {
        return false;
    };
    let Some(setting) = settings.iter().find(|setting| setting.name == name) else {
        return false;
    };
    let field = (setting.get_mut)(target);
    if field.is_some() || !(setting.is_valid)(value) {
        return false;
    }
    *field = Some(value.to_owned());
    true
}

/// Write each setting `source`, which is at `place`, has: `before`, then
/// `name:value`, then `after`.
fn write_settings<T>(
    settings: &[Setting<T>],
    source: &T,
    place: impl Fn() -> String,
    (before, after): (&str, &str),
    out: &mut String,
) -> Result<(), Error> {
    for setting in settings {
        let Some(value) = (setting.get)(source) else {
            continue;
        };
        if !(setting.is_valid)(value) {
            return Err(refused(
                format!("{}.{}", place(), setting.name),
                format!("is {value:?}, not {}", setting.form),
            ));
        }
        out.push_str(before);
        out.push_str(setting.name);
        out.push(':');
        out.push_str(value);
        out.push_str(after);
    }
    Ok(())
}

/// Whether `line` starts a block of the kind `word`.
fn starts(line: &str, word: &str) -> bool {
    line.strip_prefix(word)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

fn starts_no_cue(line: &str) -> bool {
    [NOTE, STYLE, REGION].iter().any(|word| starts(line, word))
}

/// Reads a file block by block.
#[derive(Default)]
struct Reader {
    file: WebVttSubtitle,
    notes: usize,
}

impl Reader {
    fn warn(&mut self, number: usize, message: impl std::fmt::Display) {
        self.file.warnings.push(format!("line {number}: {message}"));
    }

    /// Read the lines from the signature to the first block.
    fn header(&mut self, block: &[&str]) {
        for (number, line) in (1_usize..).zip(block) {
            let text = match number {
                1 => line.strip_prefix("WEBVTT").unwrap_or(line).trim(),
                _ => line,
            };
            if !text.is_empty() {
                self.warn(
                    number,
                    format_args!("the header text {} is left out", quoted(text)),
                );
            }
        }
    }

    /// Read `block`, which starts at line `first`.
    fn block(&mut self, first: usize, block: &[&str]) {
        match block {
            [] => {}
            [head, ..] if starts(head, NOTE) => self.notes = self.notes.saturating_add(1),
            [head, ..] if starts_no_cue(head) && !self.file.cues.is_empty() => self.warn(
                first,
                format_args!(
                    "the {} block is left out, players ignore one after a cue",
                    head.trim_end()
                ),
            ),
            [head, body @ ..] if starts(head, STYLE) => self.file.styles.push(body.join("\n")),
            [head, body @ ..] if starts(head, REGION) => {
                let mut region = WebVttRegion::default();
                for (number, line) in (first.saturating_add(1)..).zip(body) {
                    for token in line.split_whitespace() {
                        if !set(&REGION_SETTINGS, &mut region, token) {
                            self.warn(
                                number,
                                format_args!("the region setting {} is left out", quoted(token)),
                            );
                        }
                    }
                }
                self.file.regions.push(region);
            }
            [times, ..] if times.contains(ARROW) => self.cue(first, times, block),
            [_, times, ..] if times.contains(ARROW) => {
                self.cue(first.saturating_add(1), times, block);
            }
            [head, ..] => self.warn(
                first,
                format_args!(
                    "{} is left out up to the next blank line or cue, it is no cue",
                    quoted(head)
                ),
            ),
        }
    }

    /// Read the cue `block`, whose times are `times` at line `number`.
    fn cue(&mut self, number: usize, times: &str, block: &[&str]) {
        // Players read times without a space beside the arrow, fasrt does
        // not.
        let text = format!(
            "WEBVTT\n\n{}\n",
            block.join("\n").replacen(ARROW, " --> ", 1)
        );
        let read = match Parser::new(&text).next() {
            Some(Ok(Block::Cue(cue))) => {
                let header = cue.header_ref();
                cue_time(header.start())
                    .zip(cue_time(header.end()))
                    .map(|(start_ms, end_ms)| WebVttCue {
                        id: header.identifier().map(|id| id.as_str().to_owned()),
                        start_ms,
                        end_ms,
                        settings: WebVttCueSettings::default(),
                        text: (*cue.body_ref()).to_owned(),
                    })
            }
            _ => None,
        };
        let Some(mut cue) = read else {
            self.warn(
                number,
                format_args!("the cue at {} is left out, that is no time", quoted(times)),
            );
            return;
        };
        let settings = times
            .split_once(ARROW)
            .into_iter()
            .flat_map(|(_, end)| end.split_whitespace().skip(1));
        for token in settings {
            if !set(&CUE_SETTINGS, &mut cue.settings, token) {
                self.warn(
                    number,
                    format_args!("the cue setting {} is left out", quoted(token)),
                );
            }
        }
        self.file.cues.push(cue);
    }
}

/// `time` in milliseconds; `None` past [`MAX_MS`].
fn cue_time(time: Timestamp) -> Option<u64> {
    // Checked first: `to_duration` overflows on far more hours.
    (time.hours().as_u64() <= MAX_MS)
        .then(|| time.to_duration())
        .and_then(millis)
}

impl WebVttSubtitle {
    /// The file `bytes`, UTF-8 or UTF-16 with a byte order mark. What it
    /// holds that cannot be kept is named in `warnings`.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let text = decode(bytes)?;
        if !lines(&text)
            .next()
            .is_some_and(|line| starts(line, "WEBVTT"))
        {
            return Err(Error::NotWebVtt);
        }
        let mut reader = Reader::default();
        let mut in_header = true;
        let mut first = 1_usize;
        let mut block: Vec<&str> = Vec::new();
        for (number, line) in (1_usize..).zip(lines(&text).chain([""])) {
            // A blank line ends a block, and so do the times of a cue, unless
            // they are the block's own: its first line, or below its ID.
            let ends = line.is_empty()
                || (line.contains(ARROW)
                    && match block.as_slice() {
                        [head] => in_header || head.contains(ARROW),
                        [head, ..] => in_header || !starts_no_cue(head),
                        [] => false,
                    });
            if ends && !block.is_empty() {
                if in_header {
                    reader.header(&block);
                    in_header = false;
                } else {
                    reader.block(first, &block);
                }
                block.clear();
            }
            if !line.is_empty() {
                if block.is_empty() {
                    first = number;
                }
                block.push(line);
            }
        }
        if reader.notes > 0 {
            let notes = format!("{} NOTE block(s) left out", reader.notes);
            reader.file.warnings.push(notes);
        }
        Ok(reader.file)
    }

    /// The file's text. Refuses a value that would break it.
    pub fn write(&self) -> Result<String, Error> {
        let mut out = "WEBVTT\n".to_owned();
        for (index, css) in self.styles.iter().enumerate() {
            check_body(css, || format!("styles[{index}]"))?;
            out.push_str("\nSTYLE\n");
            out.push_str(css);
            out.push('\n');
        }
        for (index, region) in self.regions.iter().enumerate() {
            out.push_str("\nREGION\n");
            write_settings(
                &REGION_SETTINGS,
                region,
                || format!("regions[{index}]"),
                ("", "\n"),
                &mut out,
            )?;
        }
        for (index, cue) in self.cues.iter().enumerate() {
            let place = |field: &str| format!("cues[{index}]{field}");
            out.push('\n');
            if let Some(id) = cue.id.as_deref().filter(|id| !id.is_empty()) {
                if has_line_break(id) || id.contains(ARROW) || starts_no_cue(id) {
                    return Err(refused(
                        place(".id"),
                        "has a line break or -->, or starts with NOTE, STYLE or REGION",
                    ));
                }
                out.push_str(id);
                out.push('\n');
            }
            let time = |ms| Timestamp::from_duration(Duration::from_millis(ms));
            let (start, end) = (time(cue.start_ms), time(cue.end_ms));
            if cue.end_ms <= cue.start_ms {
                return Err(refused(
                    place(""),
                    format!("does not end after it starts: {start} to {end}"),
                ));
            }
            // Writing to a `String` cannot fail.
            let _ = write!(out, "{start} --> {end}");
            write_settings(
                &CUE_SETTINGS,
                &cue.settings,
                || place(".settings"),
                (" ", ""),
                &mut out,
            )?;
            out.push('\n');
            if !cue.text.is_empty() {
                check_body(&cue.text, || place(".text"))?;
                out.push_str(&cue.text);
                out.push('\n');
            }
        }
        Ok(out)
    }
}

/// Refuse `body`, the lines of a block, when it would end the block early.
fn check_body(body: &str, place: impl FnOnce() -> String) -> Result<(), Error> {
    if body.contains(ARROW) {
        return Err(refused(place(), "has -->"));
    }
    if lines(body).any(str::is_empty) {
        return Err(refused(
            place(),
            "has a blank line, also at its start or end",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const FILE: &str = "\
WEBVTT

STYLE
::cue(b) {
  color: red;
}

REGION
id:top
width:40%
viewportanchor:10%,0%
scroll:up

intro
00:01.000 --> 00:04.500 line:0%,start position:50.5% align:left
<i>One</i>
two &amp; three

01:00:05.000 --> 01:00:06.000 region:top
four

01:00:07.000 --> 01:00:08.000
";

    fn parse(text: &str) -> WebVttSubtitle {
        WebVttSubtitle::parse(text.as_bytes()).unwrap()
    }

    fn cue(text: &str) -> WebVttCue {
        WebVttCue {
            start_ms: 1_000,
            end_ms: 2_000,
            text: text.into(),
            ..WebVttCue::default()
        }
    }

    #[test]
    fn a_file_comes_back_as_it_was() {
        let file = parse(FILE);
        assert_eq!(file.warnings, Vec::<String>::new());
        assert_eq!(file.styles, ["::cue(b) {\n  color: red;\n}"]);
        assert_eq!(file.regions[0].viewportanchor.as_deref(), Some("10%,0%"));
        let first = &file.cues[0];
        assert_eq!(first.id.as_deref(), Some("intro"));
        assert_eq!((first.start_ms, first.end_ms), (1_000, 4_500));
        assert_eq!(first.settings.line.as_deref(), Some("0%,start"));
        assert_eq!(first.text, "<i>One</i>\ntwo &amp; three");
        assert_eq!(file.cues[1].start_ms, 3_605_000);
        assert_eq!(file.cues[2].text, "");
        assert_eq!(file.write().unwrap(), FILE);
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_ends_change_nothing() {
        let windows = format!("\u{feff}{}", FILE.replace('\n', "\r\n"));
        assert_eq!(parse(&windows), parse(FILE));
    }

    #[test]
    fn an_empty_file_reads_back() {
        let written = WebVttSubtitle::default().write().unwrap();
        assert_eq!(parse(&written), WebVttSubtitle::default());
    }

    #[test]
    fn what_is_no_webvtt_file_is_refused() {
        for text in ["", "WEBVTTX\n", "1\n00:00:01,000 --> 00:00:02,000\na\n"] {
            let read = WebVttSubtitle::parse(text.as_bytes());
            assert!(matches!(read, Err(Error::NotWebVtt)), "{text}");
        }
    }

    #[test]
    fn what_parsing_leaves_out_is_named() {
        let file = parse(
            "WEBVTT - made by hand\n\
             Kind: captions\n\
             \n\
             NOTE a comment\n\
             on two lines\n\
             \n\
             REGION\n\
             id:a width:200%\n\
             \n\
             00:00:01,000 --> 00:00:02,000\n\
             lost\n\
             \n\
             00:01.000 --> 00:02.000 line:top size:50% size:60% tilt\n\
             kept\n\
             \n\
             just text\n\
             and more\n\
             \n\
             STYLE\n\
             ::cue {}\n",
        );
        assert_eq!(
            file.warnings,
            [
                "line 1: the header text `- made by hand` is left out",
                "line 2: the header text `Kind: captions` is left out",
                "line 8: the region setting `width:200%` is left out",
                "line 10: the cue at `00:00:01,000 --> 00:00:02,000` is left out, that is no time",
                "line 13: the cue setting `line:top` is left out",
                "line 13: the cue setting `size:60%` is left out",
                "line 13: the cue setting `tilt` is left out",
                "line 16: `just text` is left out up to the next blank line or cue, it is no cue",
                "line 19: the STYLE block is left out, players ignore one after a cue",
                "1 NOTE block(s) left out",
            ]
        );
        assert_eq!(
            file.cues,
            [WebVttCue {
                settings: WebVttCueSettings {
                    size: Some("50%".into()),
                    ..WebVttCueSettings::default()
                },
                ..cue("kept")
            }]
        );
    }

    #[test]
    fn times_start_a_cue_without_a_blank_line_before_them() {
        let file = parse(
            "WEBVTT\n00:01.000-->00:02.000\na\n00:01.000 --> 00:02.000\n00:01.000 --> 00:02.000\nb",
        );
        assert_eq!(file.warnings, Vec::<String>::new());
        assert_eq!(file.cues, [cue("a"), cue(""), cue("b")]);
    }

    #[test]
    fn a_time_too_late_to_compute_with_is_no_time() {
        for hours in ["99999999999", "9999999999999999", "18446744073709551615"] {
            let file = parse(&format!("WEBVTT\n\n00:01.000 --> {hours}:00:00.000\na\n"));
            assert_eq!(file.cues, [], "{hours}");
            assert_eq!(file.warnings.len(), 1);
        }
    }

    /// Why a file of two cues is not written after `edit`.
    fn refusal(edit: impl FnOnce(&mut WebVttSubtitle)) -> String {
        let mut file = WebVttSubtitle {
            cues: vec![cue("a"), cue("b")],
            ..WebVttSubtitle::default()
        };
        edit(&mut file);
        file.write().unwrap_err().to_string()
    }

    #[test]
    fn what_would_break_the_file_is_refused_with_its_place() {
        for text in ["a\n\nb", "a\n", "\na", "a\r\n\r\nb"] {
            assert_eq!(
                refusal(|file| file.cues[1].text = text.into()),
                "cues[1].text has a blank line, also at its start or end",
                "{text:?}"
            );
        }
        assert_eq!(
            refusal(|file| file.cues[1].text = "a --> b".into()),
            "cues[1].text has -->"
        );
        assert_eq!(
            refusal(|file| file.cues[1].end_ms = 1_000),
            "cues[1] does not end after it starts: 00:01.000 to 00:01.000"
        );
        for id in ["a\nb", "a --> b", "NOTE x"] {
            let refusal = refusal(|file| file.cues[0].id = Some(id.into()));
            assert!(refusal.starts_with("cues[0].id has "), "{refusal}");
        }
        assert_eq!(
            refusal(|file| file.cues[0].settings.size = Some("80".into())),
            "cues[0].settings.size is \"80\", not a percentage such as 80%"
        );
        assert_eq!(
            refusal(|file| {
                file.regions = vec![WebVttRegion {
                    id: Some("a b".into()),
                    ..WebVttRegion::default()
                }];
            }),
            "regions[0].id is \"a b\", not a name without spaces"
        );
        assert_eq!(
            refusal(|file| file.styles = vec!["a {}\n\nb {}".into()]),
            "styles[0] has a blank line, also at its start or end"
        );
    }

    #[test]
    fn settings_are_checked_by_the_formats_rules() {
        let check = |name: &str, value: &str| {
            set(
                &CUE_SETTINGS,
                &mut WebVttCueSettings::default(),
                &format!("{name}:{value}"),
            )
        };
        for (name, value) in [
            ("line", "-1"),
            ("line", "5,end"),
            ("line", "0%"),
            ("position", "100%,line-right"),
            ("vertical", "rl"),
            ("align", "center"),
        ] {
            assert!(check(name, value), "{name}:{value}");
        }
        for (name, value) in [
            ("line", ""),
            ("line", "-"),
            ("line", "5,middle"),
            ("line", "-5%"),
            ("position", "50"),
            ("position", "101%"),
            ("size", "1e1%"),
            ("size", "nan%"),
            ("size", "1.2.3%"),
            ("vertical", "up"),
            ("align", "middle"),
            ("Align", "left"),
        ] {
            assert!(!check(name, value), "{name}:{value}");
        }
    }
}
