//! ASS (`[V4+ Styles]`) files.

use crate::source::{decode, deserialize_ms, has_line_break, lines, millis, quoted};
use crate::{Error, refused};
use fasrt::ass::text::{TextParser, TextToken};
use fasrt::ass::{
    Block, Event, EventField, EventFormat, EventKind, Format, Options, Property, Section, StyleRow,
    Timestamp, Writer,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The columns of a style in the order files have them; any others follow.
const STYLE_COLUMNS: [&str; 23] = [
    "Name",
    "Fontname",
    "Fontsize",
    "PrimaryColour",
    "SecondaryColour",
    "OutlineColour",
    "BackColour",
    "Bold",
    "Italic",
    "Underline",
    "StrikeOut",
    "ScaleX",
    "ScaleY",
    "Spacing",
    "Angle",
    "BorderStyle",
    "Outline",
    "Shadow",
    "Alignment",
    "MarginL",
    "MarginR",
    "MarginV",
    "Encoding",
];

/// The columns of an event, as [`EventFormat::ass`] orders them.
const EVENT_COLUMNS: &str =
    "Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text";

/// An ASS file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssSubtitle {
    /// The `Key: Value` lines of `[Script Info]`, such as `PlayResX`.
    pub info: BTreeMap<String, String>,
    /// The styles, each a record keyed by the columns of the `Format:`
    /// line: `Name`, `Fontname`, `Fontsize`, `PrimaryColour`, and so on.
    /// Every style has the same columns.
    pub styles: Vec<BTreeMap<String, String>>,
    /// The lines of `[Events]`, in the order of the file.
    pub events: Vec<AssEvent>,
    /// The lines of every other section, such as `Fonts`, by its name.
    pub sections: BTreeMap<String, Vec<String>>,
    /// What parsing left out of the file or replaced. Not written.
    pub warnings: Vec<String>,
}

impl Default for AssSubtitle {
    /// A file without styles and events.
    fn default() -> Self {
        Self {
            info: BTreeMap::from([("ScriptType".to_owned(), "v4.00+".to_owned())]),
            styles: Vec::new(),
            events: Vec::new(),
            sections: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }
}

/// A line of `[Events]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssEvent {
    /// Players show `Dialogue` lines only.
    #[serde(default)]
    pub kind: AssEventKind,
    /// Higher layers are drawn over lower ones.
    #[serde(default)]
    pub layer: i32,
    /// Milliseconds. Written in hundredths of a second, rounded down.
    #[serde(deserialize_with = "deserialize_ms")]
    pub start_ms: u64,
    /// Milliseconds, as `start_ms`.
    #[serde(deserialize_with = "deserialize_ms")]
    pub end_ms: u64,
    /// The `Name` of its style.
    #[serde(default = "default_style")]
    pub style: String,
    /// Who speaks.
    #[serde(default)]
    pub name: String,
    /// Pixels; 0: the style's.
    #[serde(default)]
    pub margin_l: u32,
    /// Pixels; 0: the style's.
    #[serde(default)]
    pub margin_r: u32,
    /// Pixels; 0: the style's.
    #[serde(default)]
    pub margin_v: u32,
    #[serde(default)]
    pub effect: String,
    /// The raw text, with its override tags and `\N` line breaks.
    /// `AssSubtitle.parseText` takes it apart.
    pub text: String,
}

fn default_style() -> String {
    "Default".to_owned()
}

/// The keyword of an event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AssEventKind {
    #[default]
    Dialogue,
    Comment,
    Picture,
    Sound,
    Movie,
    Command,
}

impl From<EventKind> for AssEventKind {
    fn from(kind: EventKind) -> Self {
        match kind {
            EventKind::Dialogue => Self::Dialogue,
            EventKind::Comment => Self::Comment,
            EventKind::Picture => Self::Picture,
            EventKind::Sound => Self::Sound,
            EventKind::Movie => Self::Movie,
            EventKind::Command => Self::Command,
        }
    }
}

impl From<AssEventKind> for EventKind {
    fn from(kind: AssEventKind) -> Self {
        match kind {
            AssEventKind::Dialogue => Self::Dialogue,
            AssEventKind::Comment => Self::Comment,
            AssEventKind::Picture => Self::Picture,
            AssEventKind::Sound => Self::Sound,
            AssEventKind::Movie => Self::Movie,
            AssEventKind::Command => Self::Command,
        }
    }
}

/// A piece of an event's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssToken {
    /// Text as it is shown.
    Text { text: String },
    /// A line break: `\N`, or `\n` (`soft`), which players may show as a
    /// space.
    Break { soft: bool },
    /// A space that does not break: `\h`.
    HardSpace,
    /// An override tag: `\pos(10,20)` has the name `pos` and the arguments
    /// `(10,20)`, `\i1` the name `i` and the arguments `1`.
    Tag { name: String, args: String },
    /// Drawing commands, between `\p1` and `\p0`. Not text.
    Drawing { commands: String },
}

/// The section `line` starts, inside section `inside`.
fn section_header<'a>(line: &'a str, inside: Option<Section<'_>>) -> Option<Section<'a>> {
    let line = line.trim();
    let section = Section::new(line.strip_prefix('[')?.strip_suffix(']')?);
    // An embedded font or picture is encoded in the characters from `!` to
    // `` ` ``, brackets included.
    let is_payload = inside.is_some_and(|inside| inside.is_resource())
        && matches!(section, Section::Other(_))
        && line.bytes().all(|byte| matches!(byte, b'!'..=b'`'));
    (!is_payload).then_some(section)
}

/// Reads a file line by line.
struct Reader<'a> {
    file: AssSubtitle,
    section: Option<Section<'a>>,
    /// Whether a section every ASS file has was seen.
    is_ass: bool,
    style_columns: Vec<&'a str>,
    event_format: EventFormat,
    comments: usize,
}

impl<'a> Reader<'a> {
    fn warn(&mut self, number: usize, message: impl std::fmt::Display) {
        self.file.warnings.push(format!("line {number}: {message}"));
    }

    fn line(&mut self, number: usize, line: &'a str) -> Result<(), Error> {
        if let Some(section) = section_header(line, self.section) {
            match section {
                Section::V4Styles => return Err(Error::Ssa),
                Section::ScriptInfo | Section::V4PlusStyles | Section::Events => {
                    self.is_ass = true;
                }
                Section::Fonts | Section::Graphics | Section::Other(_) => {
                    self.file
                        .sections
                        .entry(section.as_str().to_owned())
                        .or_default();
                }
            }
            self.section = Some(section);
            self.style_columns = STYLE_COLUMNS.to_vec();
            self.event_format = EventFormat::ass();
            return Ok(());
        }
        if line.trim().is_empty() {
            return Ok(());
        }
        let Some(section) = self.section else {
            self.warn(
                number,
                format_args!("{} is left out, it is in no section", quoted(line)),
            );
            return Ok(());
        };
        if let Section::Fonts | Section::Graphics | Section::Other(_) = section {
            if let Some(lines) = self.file.sections.get_mut(section.as_str()) {
                lines.push(line.to_owned());
            }
            return Ok(());
        }
        if line.trim_start().starts_with(';') {
            self.comments = self.comments.saturating_add(1);
            return Ok(());
        }
        let known = line
            .split_once(':')
            .map(|(key, value)| (key.trim(), value.trim_start_matches([' ', '\t'])))
            .is_some_and(|(key, value)| match section {
                Section::ScriptInfo => self.info(number, key, value),
                Section::Events => self.event(number, line, key, value),
                _ => self.style(number, key, value),
            });
        if !known {
            self.warn(
                number,
                format_args!(
                    "{} is left out, it is no line of {section}",
                    quoted(line.trim())
                ),
            );
        }
        Ok(())
    }

    /// Read a line of `[Script Info]`; whether it is one.
    fn info(&mut self, number: usize, key: &str, value: &str) -> bool {
        if key.is_empty() {
            return false;
        }
        let value = value.trim_end();
        let earlier = self.file.info.insert(key.to_owned(), value.to_owned());
        if let Some(earlier) = earlier.filter(|earlier| earlier != value) {
            self.warn(
                number,
                format_args!(
                    "{} is given again, its earlier value {} is left out",
                    quoted(key),
                    quoted(&earlier)
                ),
            );
        }
        true
    }

    /// Read a line of `[V4+ Styles]`; whether it is one.
    fn style(&mut self, number: usize, key: &str, value: &'a str) -> bool {
        if key.eq_ignore_ascii_case("Format") {
            self.style_columns = Format::new(value).fields().collect();
            return true;
        }
        if !key.eq_ignore_ascii_case("Style") {
            return false;
        }
        let mut values = StyleRow::new(value).fields();
        let style = self
            .style_columns
            .iter()
            .zip(values.by_ref())
            .filter(|(column, _)| !column.is_empty())
            .map(|(column, value)| ((*column).to_owned(), value.to_owned()))
            .collect();
        self.file.styles.push(style);
        let extra: Vec<&str> = values.collect();
        if !extra.is_empty() {
            self.warn(
                number,
                format_args!(
                    "{} is left out, the style has more fields than the Format: line",
                    quoted(&extra.join(","))
                ),
            );
        }
        true
    }

    /// Read `line`, `key: value`, of `[Events]`; whether it is one.
    fn event(&mut self, number: usize, line: &str, key: &str, value: &'a str) -> bool {
        if key.eq_ignore_ascii_case("Format") {
            let format = Format::new(value);
            if format.event_format().is_empty() {
                return false;
            }
            self.event_format = format.event_format();
            for column in format.fields() {
                if matches!(
                    EventField::new(column),
                    None | Some(EventField::Marked | EventField::ReadOrder)
                ) {
                    self.warn(
                        number,
                        format_args!("the column {} of the events is left out", quoted(column)),
                    );
                }
            }
            return true;
        }
        let Some(kind) = EventKind::new(key) else {
            return false;
        };
        let format = self.event_format;
        let Ok(event) = Event::parse_fields_with(kind, value, &format, &Options::lossy()) else {
            return false;
        };
        let time = |time: Option<Timestamp>| time.and_then(|time| millis(time.to_duration()));
        let (Some(start_ms), Some(end_ms)) = (time(event.start()), time(event.end())) else {
            self.warn(
                number,
                format_args!(
                    "{} is left out, its start or end is no time",
                    quoted(line.trim())
                ),
            );
            return true;
        };
        let found = value.splitn(format.len(), ',').count();
        if found < format.len() {
            self.warn(
                number,
                format_args!(
                    "the event has {found} of {} fields, the others are empty",
                    format.len()
                ),
            );
        }
        for (field, is_read) in [
            (EventField::Layer, event.layer().is_some()),
            (EventField::MarginL, event.margin_l().is_some()),
            (EventField::MarginR, event.margin_r().is_some()),
            (EventField::MarginV, event.margin_v().is_some()),
        ] {
            let raw = format
                .index_of(field)
                .and_then(|index| event.field(index))
                .map_or("", str::trim);
            if !is_read && !raw.is_empty() {
                self.warn(
                    number,
                    format_args!("{field} {} is left out, 0 is used", quoted(raw)),
                );
            }
        }
        self.file.events.push(AssEvent {
            kind: event.kind().into(),
            layer: event.layer().unwrap_or(0),
            start_ms,
            end_ms,
            style: event.style().unwrap_or_default().to_owned(),
            name: event.name().unwrap_or_default().to_owned(),
            margin_l: event.margin_l().unwrap_or(0),
            margin_r: event.margin_r().unwrap_or(0),
            margin_v: event.margin_v().unwrap_or(0),
            effect: event.effect().unwrap_or_default().to_owned(),
            text: event.text().to_owned(),
        });
        true
    }

    /// The file, once every line was read.
    fn finish(mut self) -> Result<AssSubtitle, Error> {
        if !self.is_ass {
            return Err(Error::NotAss);
        }
        let columns = columns(&self.file.styles);
        for (index, style) in self.file.styles.iter_mut().enumerate() {
            for column in &columns {
                if !style.contains_key(column) {
                    style.insert(column.clone(), String::new());
                    self.file
                        .warnings
                        .push(format!("styles[{index}] has no {column}: it is empty"));
                }
            }
        }
        if self.comments > 0 {
            self.file
                .warnings
                .push(format!("{} comment line(s) (;) left out", self.comments));
        }
        Ok(self.file)
    }
}

/// Every column the styles have, in the order they are written.
fn columns(styles: &[BTreeMap<String, String>]) -> Vec<String> {
    let names: BTreeSet<&String> = styles.iter().flat_map(BTreeMap::keys).collect();
    let mut names: Vec<String> = names.into_iter().cloned().collect();
    names.sort_by_key(|name| {
        STYLE_COLUMNS
            .iter()
            .position(|known| name.eq_ignore_ascii_case(known))
            .unwrap_or(STYLE_COLUMNS.len())
    });
    names
}

/// Refuse `value`, a field before the last of a row, when it would end the
/// field or the row early.
fn check_field(value: &str, place: impl FnOnce() -> String) -> Result<(), Error> {
    if value.contains(',') {
        return Err(refused(place(), "has a comma"));
    }
    check_line(value, place)
}

fn check_line(value: &str, place: impl FnOnce() -> String) -> Result<(), Error> {
    if has_line_break(value) {
        return Err(refused(place(), "has a line break"));
    }
    Ok(())
}

impl AssSubtitle {
    /// The file `bytes`, UTF-8 or UTF-16 with a byte order mark. What it
    /// holds that cannot be kept is named in `warnings`.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let text = decode(bytes)?;
        let mut reader = Reader {
            file: Self {
                info: BTreeMap::new(),
                ..Self::default()
            },
            section: None,
            is_ass: false,
            style_columns: Vec::new(),
            event_format: EventFormat::ass(),
            comments: 0,
        };
        for (number, line) in (1_usize..).zip(lines(&text)) {
            reader.line(number, line)?;
        }
        reader.finish()
    }

    /// The file's text. Refuses a value that would break it.
    pub fn write(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_info(&mut writer)?;
        self.write_styles(&mut writer)?;
        self.write_sections(&mut writer)?;
        self.write_events(&mut writer)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::Io(std::io::Error::other(error)))
    }

    fn write_info(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        writer.write(&Block::Section(Section::ScriptInfo))?;
        for (key, value) in &self.info {
            let place = || format!("info[{key:?}]");
            if key.trim().is_empty()
                || key.contains(':')
                || key.trim_start().starts_with([';', '['])
            {
                return Err(refused(
                    place(),
                    "is no key: it is empty, has a colon, or starts with ; or [",
                ));
            }
            check_line(key, place)?;
            check_line(value, place)?;
            writer.write(&Block::Property(Property::new(key, value)))?;
        }
        Ok(())
    }

    fn write_styles(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        writer.write(&Block::Section(Section::V4PlusStyles))?;
        let columns = columns(&self.styles);
        for column in &columns {
            let place = || format!("the column {column:?} of the styles");
            check_field(column, place)?;
            if column.trim().is_empty() {
                return Err(refused(place(), "is empty"));
            }
        }
        let format = if columns.is_empty() {
            STYLE_COLUMNS.join(", ")
        } else {
            columns.join(", ")
        };
        writer.write(&Block::Format(Format::new(&format)))?;
        for (index, style) in self.styles.iter().enumerate() {
            let mut row = String::new();
            for (position, column) in columns.iter().enumerate() {
                let Some(value) = style.get(column) else {
                    return Err(refused(
                        format!("styles[{index}]"),
                        format!("has no {column}, which another style has"),
                    ));
                };
                check_field(value, || format!("styles[{index}].{column}"))?;
                if position > 0 {
                    row.push(',');
                }
                row.push_str(value);
            }
            writer.write(&Block::Style(StyleRow::new(&row)))?;
        }
        Ok(())
    }

    fn write_sections(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        // The embedded files last: the header of a section after them could
        // read as more of their data, except that of `[Events]`.
        let (files, others): (Vec<_>, Vec<_>) = self
            .sections
            .iter()
            .map(|(name, lines)| (Section::new(name), lines))
            .partition(|(section, _)| section.is_resource());
        for (section, lines) in others.into_iter().chain(files) {
            let place = || format!("sections[{:?}]", section.as_str());
            if !matches!(
                section,
                Section::Fonts | Section::Graphics | Section::Other(_)
            ) {
                return Err(refused(place(), "is written from the other fields"));
            }
            check_line(section.as_str(), place)?;
            writer.write(&Block::Section(section))?;
            for (index, line) in lines.iter().enumerate() {
                let place = || format!("{}[{index}]", place());
                check_line(line, place)?;
                if section_header(line, Some(section)).is_some() {
                    return Err(refused(place(), "would start a section"));
                }
                writer.write(&Block::Data(line))?;
            }
        }
        Ok(())
    }

    fn write_events(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        writer.write(&Block::Section(Section::Events))?;
        writer.write(&Block::Format(Format::new(EVENT_COLUMNS)))?;
        for (index, event) in self.events.iter().enumerate() {
            for (name, value) in [
                ("style", &event.style),
                ("name", &event.name),
                ("effect", &event.effect),
            ] {
                check_field(value, || format!("events[{index}].{name}"))?;
            }
            check_line(&event.text, || format!("events[{index}].text"))?;
            let time = |ms| Timestamp::from_duration(Duration::from_millis(ms));
            let (start, end) = (time(event.start_ms), time(event.end_ms));
            // A comment is never shown, and tools write theirs with no
            // duration.
            if end <= start && event.kind != AssEventKind::Comment {
                return Err(refused(
                    format!("events[{index}]"),
                    format!("does not end after it starts: {start} to {end}"),
                ));
            }
            writer.write_event(
                &Event::new(event.kind.into(), &event.text)
                    .with_layer(Some(event.layer))
                    .with_start(Some(start))
                    .with_end(Some(end))
                    .with_style(Some(&event.style))
                    .with_name(Some(&event.name))
                    .with_margin_l(Some(event.margin_l))
                    .with_margin_r(Some(event.margin_r))
                    .with_margin_v(Some(event.margin_v))
                    .with_effect(Some(&event.effect)),
            )?;
        }
        Ok(())
    }

    /// The text of an event taken apart. A `{` that is never closed is
    /// text, as players show it; a comment in braces is left out.
    pub fn parse_text(text: &str) -> Vec<AssToken> {
        let mut tokens: Vec<AssToken> = Vec::new();
        for token in TextParser::new(text) {
            let token = match token {
                TextToken::Text(run) | TextToken::EscapedBrace(run) => {
                    if let Some(AssToken::Text { text }) = tokens.last_mut() {
                        text.push_str(run);
                        continue;
                    }
                    AssToken::Text {
                        text: run.to_owned(),
                    }
                }
                TextToken::Drawing(run) => {
                    if let Some(AssToken::Drawing { commands }) = tokens.last_mut() {
                        commands.push_str(run);
                        continue;
                    }
                    AssToken::Drawing {
                        commands: run.to_owned(),
                    }
                }
                TextToken::HardBreak => AssToken::Break { soft: false },
                TextToken::SoftBreak => AssToken::Break { soft: true },
                TextToken::HardSpace => AssToken::HardSpace,
                TextToken::Override(block) => {
                    tokens.extend(block.tags().map(|tag| AssToken::Tag {
                        name: tag.name().to_owned(),
                        args: tag.args().to_owned(),
                    }));
                    continue;
                }
            };
            tokens.push(token);
        }
        tokens
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const FILE: &str = "\
[Script Info]
PlayResX: 1920
ScriptType: v4.00+

[V4+ Styles]
Format: Name, Fontname, Fontsize, Encoding
Style: Default,Arial,48,1
Style: Top,Noto Sans,40,1

[Aegisub Project Garbage]
Active Line: 3
no colon here
; kept: this section is not ours

[Fonts]
fontname: a.ttf
[BC]
;!:`

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.50,Default,Rin,0,0,10,,{\\i1}One, two{\\i0} \\N three 
Comment: 1,0:00:00.00,0:00:00.00,Top,,0,0,0,fx,note
";

    fn parse(text: &str) -> AssSubtitle {
        AssSubtitle::parse(text.as_bytes()).unwrap()
    }

    /// The one event line `row` after the usual `Format:`.
    fn events(row: &str) -> AssSubtitle {
        parse(&format!("[Events]\nFormat: {EVENT_COLUMNS}\n{row}\n"))
    }

    fn event(text: &str) -> AssEvent {
        AssEvent {
            kind: AssEventKind::Dialogue,
            layer: 0,
            start_ms: 1_000,
            end_ms: 2_000,
            style: default_style(),
            name: String::new(),
            margin_l: 0,
            margin_r: 0,
            margin_v: 0,
            effect: String::new(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_file_comes_back_as_it_was() {
        let file = parse(FILE);
        assert_eq!(file.warnings, Vec::<String>::new());
        assert_eq!(file.styles[1]["Fontname"], "Noto Sans");
        assert_eq!(
            file.events[0],
            AssEvent {
                end_ms: 3_500,
                name: "Rin".into(),
                margin_v: 10,
                ..event("{\\i1}One, two{\\i0} \\N three ")
            }
        );
        assert_eq!(file.sections["Fonts"], ["fontname: a.ttf", "[BC]", ";!:`"]);
        assert_eq!(file.write().unwrap(), FILE);
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_ends_change_nothing() {
        let windows = format!("\u{feff}{}", FILE.replace('\n', "\r\n"));
        assert_eq!(parse(&windows), parse(FILE));
    }

    #[test]
    fn padded_margins_are_numbers() {
        let file = events("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0010,0000,0005,,x");
        assert_eq!(file.warnings, Vec::<String>::new());
        assert_eq!((file.events[0].margin_l, file.events[0].margin_v), (10, 5));
    }

    #[test]
    fn an_empty_file_reads_back() {
        let written = AssSubtitle::default().write().unwrap();
        assert_eq!(parse(&written), AssSubtitle::default());
    }

    #[test]
    fn what_is_no_ass_file_is_refused() {
        for text in ["", "hello", "WEBVTT\n", "[Fonts]\nx\n"] {
            let read = AssSubtitle::parse(text.as_bytes());
            assert!(matches!(read, Err(Error::NotAss)), "{text}");
        }
        assert!(matches!(
            AssSubtitle::parse(b"[Script Info]\n[V4 Styles]\n"),
            Err(Error::Ssa)
        ));
    }

    #[test]
    fn what_parsing_leaves_out_is_named() {
        let file = parse(
            "stray\n\
             [Script Info]\n\
             ; made by hand\n\
             Title: a\n\
             Title: b\n\
             no property\n\
             [V4+ Styles]\n\
             Format: Name, Fontname\n\
             Style: Default,Arial,1\n\
             Style: Short\n\
             [Events]\n\
             Format: Marked, Start, End, MarginL, Text\n\
             Dialogue: 0,0:00:xx.00,0:00:02.00,0,lost\n\
             Dialogue: 0,0:00:01.00,0:00:02.00,wide,kept\n\
             Dialogue: 0,0:00:01.00,0:00:02.00\n\
             Dialog: 0,0:00:01.00,0:00:02.00,0,typo\n",
        );
        assert_eq!(
            file.warnings,
            [
                "line 1: `stray` is left out, it is in no section",
                "line 5: `Title` is given again, its earlier value `a` is left out",
                "line 6: `no property` is left out, it is no line of [Script Info]",
                "line 9: `1` is left out, the style has more fields than the Format: line",
                "line 12: the column `Marked` of the events is left out",
                "line 13: `Dialogue: 0,0:00:xx.00,0:00:02.00,0,lost` is left out, its start or \
                 end is no time",
                "line 14: MarginL `wide` is left out, 0 is used",
                "line 15: the event has 3 of 5 fields, the others are empty",
                "line 16: `Dialog: 0,0:00:01.00,0:00:02.00,0,typo` is left out, it is no line of \
                 [Events]",
                "styles[1] has no Fontname: it is empty",
                "1 comment line(s) (;) left out",
            ]
        );
        assert_eq!(file.info["Title"], "b");
        let texts: Vec<&str> = file.events.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["kept", ""]);
        // What is left is a whole file.
        file.write().unwrap();
    }

    #[test]
    fn a_time_too_late_to_compute_with_is_no_time() {
        let file = events("Dialogue: 0,0:00:01.00,18446744073709551615:00:02.00,Default,,0,0,0,,x");
        assert_eq!(file.events, []);
        assert_eq!(file.warnings.len(), 1);
    }

    /// Why the default file is not written after `edit`.
    fn refusal(edit: impl FnOnce(&mut AssSubtitle)) -> String {
        let mut file = AssSubtitle {
            events: vec![event("a"), event("b")],
            ..AssSubtitle::default()
        };
        edit(&mut file);
        file.write().unwrap_err().to_string()
    }

    #[test]
    fn what_would_break_the_file_is_refused_with_its_place() {
        let style = |fields: &[(&str, &str)]| -> BTreeMap<String, String> {
            fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect()
        };
        assert_eq!(
            refusal(|file| file.events[1].name = "a,b".into()),
            "events[1].name has a comma"
        );
        assert_eq!(
            refusal(|file| file.events[1].style = "a,b".into()),
            "events[1].style has a comma"
        );
        assert_eq!(
            refusal(|file| file.events[0].effect = "a\rb".into()),
            "events[0].effect has a line break"
        );
        assert_eq!(
            refusal(|file| file.events[1].text = "a\nDialogue: b".into()),
            "events[1].text has a line break"
        );
        // The same hundredth of a second.
        assert_eq!(
            refusal(|file| file.events[1].end_ms = 1_009),
            "events[1] does not end after it starts: 0:00:01.00 to 0:00:01.00"
        );
        assert_eq!(
            refusal(|file| {
                file.styles = vec![
                    style(&[("Name", "A"), ("Bold", "0")]),
                    style(&[("Name", "B")]),
                ];
            }),
            "styles[1] has no Bold, which another style has"
        );
        assert_eq!(
            refusal(|file| file.styles = vec![style(&[("Name", "A,B")])]),
            "styles[0].Name has a comma"
        );
        assert_eq!(
            refusal(|file| {
                file.info.insert("Title".into(), "a\nb".into());
            }),
            "info[\"Title\"] has a line break"
        );
        assert!(
            refusal(|file| {
                file.info.insert("[Events]".into(), "a".into());
            })
            .starts_with("info[\"[Events]\"] is no key")
        );
        assert_eq!(
            refusal(|file| {
                file.sections.insert("events".into(), Vec::new());
            }),
            "sections[\"Events\"] is written from the other fields"
        );
        assert_eq!(
            refusal(|file| {
                file.sections.insert("X".into(), vec!["[Events]".into()]);
            }),
            "sections[\"X\"][0] would start a section"
        );
    }

    #[test]
    fn a_section_after_an_embedded_font_is_not_read_as_its_data() {
        let mut file = AssSubtitle::default();
        file.sections.insert("Fonts".into(), vec!["ABC".into()]);
        file.sections.insert("ZZZ".into(), vec!["x".into()]);
        assert_eq!(parse(&file.write().unwrap()), file);
    }

    #[test]
    fn times_are_any_number_in_range() {
        let read = |start: serde_json::Value| {
            serde_json::from_value::<AssEvent>(
                serde_json::json!({ "start_ms": start, "end_ms": 5_000, "text": "x" }),
            )
            .map(|event| event.start_ms)
        };
        assert_eq!(read(serde_json::json!(1_000)).unwrap(), 1_000);
        assert_eq!(read(serde_json::json!(1_000.6)).unwrap(), 1_001);
        for start in [
            serde_json::json!(-1),
            serde_json::json!(1e300),
            serde_json::json!(null),
        ] {
            assert!(read(start.clone()).is_err(), "{start}");
        }
    }

    fn text(text: &str) -> AssToken {
        AssToken::Text { text: text.into() }
    }

    fn tag(name: &str, args: &str) -> AssToken {
        AssToken::Tag {
            name: name.into(),
            args: args.into(),
        }
    }

    #[test]
    fn a_text_is_taken_apart() {
        assert_eq!(
            AssSubtitle::parse_text("{\\i1\\t(0,500,\\frz360)}One\\Ntwo\\nthree\\hfour \\{x\\}"),
            [
                tag("i", "1"),
                tag("t", "(0,500,\\frz360)"),
                text("One"),
                AssToken::Break { soft: false },
                text("two"),
                AssToken::Break { soft: true },
                text("three"),
                AssToken::HardSpace,
                text("four {x}"),
            ]
        );
    }

    #[test]
    fn a_brace_that_opens_no_block_is_text() {
        assert_eq!(AssSubtitle::parse_text("a {b \\c"), [text("a {b \\c")]);
        assert_eq!(AssSubtitle::parse_text("{a{b}text"), [text("text")]);
    }

    #[test]
    fn a_drawing_is_told_from_the_text_after_it() {
        assert_eq!(
            AssSubtitle::parse_text("{\\p1}m 0 0{\\p0}shown"),
            [
                tag("p", "1"),
                AssToken::Drawing {
                    commands: "m 0 0".into()
                },
                tag("p", "0"),
                text("shown"),
            ]
        );
    }
}
