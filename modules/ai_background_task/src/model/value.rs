//! The checked values a job is made of. None of them can hold a flag, an
//! absolute path, a URL or a path that leaves its directory: each is checked
//! where it is built, whether it comes from a script, the task table or the
//! wire, and is valid from then on.

use super::is_input_name;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// The longest path of an input's file, in bytes: no stored key is longer.
const MAX_PATH_BYTES: usize = 512;
/// The longest name of an output, in bytes.
const MAX_NAME_BYTES: usize = 128;
/// What the runner writes into `out/` itself.
const RESERVED_NAMES: [&str; 2] = ["stdout.log", "stderr.log"];

/// Why a value or a job is refused: a fixed sentence the model may be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(pub &'static str);

/// Whether `segment` can name a stored file or directory: letters, digits,
/// `.`, `_` and `-`, and neither `.` nor `..`.
fn is_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// The name of one of the task's inputs: its directory under `in/`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct InputName(String);

impl InputName {
    pub fn new(name: String) -> Result<Self, Invalid> {
        if is_input_name(&name) {
            Ok(Self(name))
        } else {
            Err(Invalid("an input's name is 1 to 32 of a-z 0-9 _ -"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for InputName {
    type Error = Invalid;

    fn try_from(name: String) -> Result<Self, Invalid> {
        Self::new(name)
    }
}

impl From<InputName> for String {
    fn from(name: InputName) -> Self {
        name.0
    }
}

/// A path under an input, as the file is stored: segments of letters,
/// digits, `.`, `_` and `-` joined by `/`, without `.` or `..`, not starting
/// with `/`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct RelPath(String);

impl RelPath {
    pub fn new(path: String) -> Result<Self, Invalid> {
        if path.len() <= MAX_PATH_BYTES && path.split('/').all(is_segment) {
            Ok(Self(path))
        } else {
            Err(Invalid(
                "a path is relative to its input: segments of letters, digits, . _ - joined by /, \
                 without . or .., at most 512 bytes",
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RelPath {
    type Error = Invalid;

    fn try_from(path: String) -> Result<Self, Invalid> {
        Self::new(path)
    }
}

impl From<RelPath> for String {
    fn from(path: RelPath) -> Self {
        path.0
    }
}

/// The name of a file written into the output directory: 1 to 128 letters,
/// digits, `.`, `_` and `-`, starting with a letter or digit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct OutputName(String);

impl OutputName {
    pub fn new(name: String) -> Result<Self, Invalid> {
        let starts_plain = name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphanumeric());
        if starts_plain
            && name.len() <= MAX_NAME_BYTES
            && is_segment(&name)
            && !RESERVED_NAMES.contains(&name.as_str())
        {
            Ok(Self(name))
        } else {
            Err(Invalid(
                "an output's name is 1 to 128 letters, digits, . _ -, starting with a letter or \
                 digit, and not stdout.log or stderr.log",
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for OutputName {
    type Error = Invalid;

    fn try_from(name: String) -> Result<Self, Invalid> {
        Self::new(name)
    }
}

impl From<OutputName> for String {
    fn from(name: OutputName) -> Self {
        name.0
    }
}

/// A track's language as an ISO 639 code of two or three lowercase letters,
/// such as `jpn`, `eng` or `und`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
pub struct Language(String);

impl Language {
    pub fn new(code: String) -> Result<Self, Invalid> {
        if (2..=3).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_lowercase()) {
            Ok(Self(code))
        } else {
            Err(Invalid(
                "a language is an ISO 639 code of two or three lowercase letters",
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Language {
    type Error = Invalid;

    fn try_from(code: String) -> Result<Self, Invalid> {
        Self::new(code)
    }
}

impl From<Language> for String {
    fn from(code: Language) -> Self {
        code.0
    }
}

/// An integer from `MIN` to `MAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Ranged<const MIN: u32, const MAX: u32>(u32);

impl<const MIN: u32, const MAX: u32> Ranged<MIN, MAX> {
    pub fn new(value: u32) -> Result<Self, Invalid> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(Invalid("a number is outside its range"))
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl<const MIN: u32, const MAX: u32> TryFrom<u32> for Ranged<MIN, MAX> {
    type Error = Invalid;

    fn try_from(value: u32) -> Result<Self, Invalid> {
        Self::new(value)
    }
}

impl<const MIN: u32, const MAX: u32> From<Ranged<MIN, MAX>> for u32 {
    fn from(value: Ranged<MIN, MAX>) -> Self {
        value.0
    }
}

impl<const MIN: u32, const MAX: u32> JsonSchema for Ranged<MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Integer{MIN}To{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "integer", "minimum": MIN, "maximum": MAX })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_under_its_input() {
        // `-i` is a stored file's name like any other: a path is only ever
        // used behind `in/<input>/`.
        for path in ["a.mkv", "BDMV/STREAM/00002.m2ts", "x_1/y-2/z.3", "-i"] {
            assert!(RelPath::new(path.into()).is_ok(), "{path:?}");
        }
        for path in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a//b",
            "./a",
            "a/",
            "a b",
            "a|b",
            "concat:a",
            "http://host/x",
            "a\0b",
            "a\nb",
            "%03d.png",
            "日本語.mkv",
        ] {
            assert!(RelPath::new(path.into()).is_err(), "{path:?}");
        }
        assert!(RelPath::new("a/".repeat(256) + "b").is_err());
    }

    #[test]
    fn an_output_name_is_one_plain_file_name() {
        for name in ["episode-01", "a.mkv", "A_1.b-2", &"a".repeat(128)] {
            assert!(OutputName::new(name.into()).is_ok(), "{name:?}");
        }
        for name in [
            "",
            ".",
            "..",
            ".hidden",
            "-o",
            "_x",
            "a/b",
            "../a",
            "/tmp/a",
            "a b",
            "a:b",
            "a%d",
            "stdout.log",
            "stderr.log",
            &"a".repeat(129),
        ] {
            assert!(OutputName::new(name.into()).is_err(), "{name:?}");
        }
    }

    #[test]
    fn a_language_is_a_short_lowercase_code() {
        for code in ["ja", "jpn", "und"] {
            assert!(Language::new(code.into()).is_ok(), "{code:?}");
        }
        for code in ["", "j", "japn", "JPN", "j-p", "j p", "jp=", "言語"] {
            assert!(Language::new(code.into()).is_err(), "{code:?}");
        }
    }

    #[test]
    fn a_number_keeps_to_its_range() {
        assert_eq!(Ranged::<1, 63>::new(1).map(Ranged::get), Ok(1));
        assert_eq!(Ranged::<1, 63>::new(63).map(Ranged::get), Ok(63));
        assert!(Ranged::<1, 63>::new(0).is_err());
        assert!(Ranged::<1, 63>::new(64).is_err());
    }

    #[test]
    fn values_are_checked_when_read_from_json() {
        assert!(serde_json::from_str::<RelPath>(r#""a/b.mkv""#).is_ok());
        assert!(serde_json::from_str::<RelPath>(r#""../b.mkv""#).is_err());
        assert!(serde_json::from_str::<OutputName>(r#""-o""#).is_err());
        assert!(serde_json::from_str::<Ranged<0, 51>>("52").is_err());
        assert!(serde_json::from_str::<Ranged<0, 51>>("-1").is_err());
    }
}
