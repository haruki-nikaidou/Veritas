//! What the server and the runner both speak: the limits of a task, its
//! tools, the typed job each tool takes and why a task can fail.

pub mod convert;
pub mod job;
pub mod value;

use std::time::Duration;

/// How long a claim holds without a report.
pub const LEASE: Duration = Duration::from_secs(60);
/// How often a runner reports while it holds a task.
pub const REPORT_EVERY: Duration = Duration::from_secs(5);
/// How many times a task is claimed before a lost runner fails it.
pub const MAX_ATTEMPTS: i32 = 3;
/// The most inputs a task reads.
pub const MAX_INPUTS: usize = 8;
/// The most files a task stores.
pub const MAX_OUTPUTS: usize = 1000;
/// The end of the tool's standard error kept with the task, in bytes.
pub const MAX_LOG_TAIL_BYTES: usize = 16 * 1024;
/// The longest progress line, in characters.
pub const MAX_PROGRESS_CHARS: usize = 500;

/// A tool a task runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Ffmpeg,
    Ffprobe,
    Mkvmerge,
    Mkvextract,
    /// The runner's own BDInfo: reads a Blu-ray folder.
    Bdinfo,
    /// Pictures of single frames, taken by ffmpeg.
    Frames,
}

impl Tool {
    /// Every tool.
    pub const ALL: [Self; 6] = [
        Self::Ffmpeg,
        Self::Ffprobe,
        Self::Mkvmerge,
        Self::Mkvextract,
        Self::Bdinfo,
        Self::Frames,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
            Self::Mkvmerge => "mkvmerge",
            Self::Mkvextract => "mkvextract",
            Self::Bdinfo => "bdinfo",
            Self::Frames => "frames",
        }
    }

    /// The tool named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.as_str() == name)
    }
}

/// Why a task failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The tool failed: a non-zero exit code, or the built-in scan's error.
    ToolExit,
    /// The runner has no such tool.
    ToolMissing,
    /// An input could not be downloaded.
    Input,
    /// An output's name cannot be a stored file's.
    OutputName,
    /// An output could not be uploaded or confirmed.
    OutputUpload,
    /// The sandbox did not start.
    Sandbox,
    /// The outputs would take the member over its storage limit.
    StorageLimit,
    /// The output directory already holds a file of an output's name.
    OutputTaken,
    /// The runner does not take the job as it was sent.
    Job,
    /// The runner stopped reporting, as many times as a task is claimed.
    /// Server-only: no runner reports it.
    RunnerLost,
}

impl Failure {
    /// Every failure.
    pub const ALL: [Self; 10] = [
        Self::ToolExit,
        Self::ToolMissing,
        Self::Input,
        Self::OutputName,
        Self::OutputUpload,
        Self::Sandbox,
        Self::StorageLimit,
        Self::OutputTaken,
        Self::Job,
        Self::RunnerLost,
    ];

    /// The name the task table stores.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ToolExit => "tool_exit",
            Self::ToolMissing => "tool_missing",
            Self::Input => "input",
            Self::OutputName => "output_name",
            Self::OutputUpload => "output_upload",
            Self::Sandbox => "sandbox",
            Self::StorageLimit => "storage_limit",
            Self::OutputTaken => "output_taken",
            Self::Job => "job",
            Self::RunnerLost => "runner_lost",
        }
    }

    /// The failure named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|failure| failure.as_str() == name)
    }

    /// What it means, in a fixed sentence the model may be shown.
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::ToolExit => "the tool exited with an error",
            Self::ToolMissing => "the runner does not have this tool",
            Self::Input => "an input could not be downloaded",
            Self::OutputName => "an output's name has characters a stored file cannot have",
            Self::OutputUpload => "an output could not be stored",
            Self::Sandbox => "the sandbox could not start",
            Self::StorageLimit => "the storage limit was reached",
            Self::OutputTaken => "the output directory already has a file of that name",
            Self::Job => "the runner does not take this job",
            Self::RunnerLost => "the runner stopped answering",
        }
    }
}

/// Whether `name` can name an input: 1 to 32 of `a-z 0-9 _ -`.
pub fn is_input_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for tool in Tool::ALL {
            assert_eq!(Tool::parse(tool.as_str()), Some(tool));
        }
        for failure in Failure::ALL {
            assert_eq!(Failure::parse(failure.as_str()), Some(failure));
        }
        assert_eq!(Tool::parse("sh"), None);
    }

    #[test]
    fn input_names_are_short_lowercase_words() {
        for name in ["disc", "a", "in_1", "x-y", &"a".repeat(32)] {
            assert!(is_input_name(name), "{name:?}");
        }
        for name in ["", "Disc", "a/b", "..", "a b", &"a".repeat(33)] {
            assert!(!is_input_name(name), "{name:?}");
        }
    }
}
