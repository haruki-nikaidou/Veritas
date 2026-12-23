//! # `subtitle`: ASS and WebVTT files as plain data
//!
//! [`AssSubtitle`] and [`WebVttSubtitle`] are a file's content as lists and
//! records a program edits, over the parsers and writers of `fasrt`. Two
//! rules hold for both formats:
//!
//! - parsing loses nothing silently: what it leaves out is named in
//!   `warnings`, with its line;
//! - writing makes no broken file: a value that would shift the columns or
//!   end a block early is refused, with its place, such as `events[12].name`.
//!
//! The text of an event or a cue stays the raw markup of its format;
//! [`AssSubtitle::parse_text`] takes that of an ASS event apart.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod ass;
mod source;
mod vtt;

pub use ass::{AssEvent, AssEventKind, AssSubtitle, AssToken};
pub use vtt::{WebVttCue, WebVttCueSettings, WebVttRegion, WebVttSubtitle};

/// Why a file was not read, or not written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file is neither UTF-8 nor UTF-16 with a byte order mark")]
    Encoding,
    #[error("this is no ASS file: it has no [Script Info], [V4+ Styles] or [Events] section")]
    NotAss,
    #[error("this is an SSA v4 file ([V4 Styles]), and only ASS (v4+) is read")]
    Ssa,
    #[error("this is no WebVTT file: its first line does not start with WEBVTT")]
    NotWebVtt,
    /// A value that would break the file.
    #[error("{place} {problem}")]
    Refused {
        /// Which field, e.g. `events[12].name`.
        place: String,
        problem: String,
    },
    #[error("the file could not be written: {0}")]
    Io(#[from] std::io::Error),
}

/// Refuse to write what is at `place`.
fn refused(place: impl Into<String>, problem: impl Into<String>) -> Error {
    Error::Refused {
        place: place.into(),
        problem: problem.into(),
    }
}
