//! The model's types to and from their protobuf messages.

use super::{Failure, Tool};
use app_protobuf::ai_background_task::api as pb;

impl From<Tool> for pb::Tool {
    fn from(tool: Tool) -> Self {
        match tool {
            Tool::Ffmpeg => Self::Ffmpeg,
            Tool::Ffprobe => Self::Ffprobe,
            Tool::Mkvmerge => Self::Mkvmerge,
            Tool::Mkvextract => Self::Mkvextract,
            Tool::Bdinfo => Self::Bdinfo,
        }
    }
}

impl TryFrom<pb::Tool> for Tool {
    type Error = ();

    fn try_from(tool: pb::Tool) -> Result<Self, ()> {
        match tool {
            pb::Tool::Unspecified => Err(()),
            pb::Tool::Ffmpeg => Ok(Self::Ffmpeg),
            pb::Tool::Ffprobe => Ok(Self::Ffprobe),
            pb::Tool::Mkvmerge => Ok(Self::Mkvmerge),
            pb::Tool::Mkvextract => Ok(Self::Mkvextract),
            pb::Tool::Bdinfo => Ok(Self::Bdinfo),
        }
    }
}

/// A runner's failure; [`Failure::RunnerLost`] has none: only the server
/// decides it.
impl TryFrom<Failure> for pb::Failure {
    type Error = ();

    fn try_from(failure: Failure) -> Result<Self, ()> {
        match failure {
            Failure::ToolExit => Ok(Self::ToolExit),
            Failure::ToolMissing => Ok(Self::ToolMissing),
            Failure::Input => Ok(Self::Input),
            Failure::OutputName => Ok(Self::OutputName),
            Failure::OutputUpload => Ok(Self::OutputUpload),
            Failure::Sandbox => Ok(Self::Sandbox),
            Failure::StorageLimit => Ok(Self::StorageLimit),
            Failure::OutputTaken => Ok(Self::OutputTaken),
            Failure::RunnerLost => Err(()),
        }
    }
}

impl TryFrom<pb::Failure> for Failure {
    type Error = ();

    fn try_from(failure: pb::Failure) -> Result<Self, ()> {
        match failure {
            pb::Failure::Unspecified => Err(()),
            pb::Failure::ToolExit => Ok(Self::ToolExit),
            pb::Failure::ToolMissing => Ok(Self::ToolMissing),
            pb::Failure::Input => Ok(Self::Input),
            pb::Failure::OutputName => Ok(Self::OutputName),
            pb::Failure::OutputUpload => Ok(Self::OutputUpload),
            pb::Failure::Sandbox => Ok(Self::Sandbox),
            pb::Failure::StorageLimit => Ok(Self::StorageLimit),
            pb::Failure::OutputTaken => Ok(Self::OutputTaken),
        }
    }
}
