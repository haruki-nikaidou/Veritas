//! The arguments and results of the operations.

use ai_toolset::ReadVfd;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use service_storage::services::grant::Grant;

/// The titles of the library, by name.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Titles {
    pub titles: Vec<Title>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Title {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TitleIdArgs {
    /// The title's ID.
    pub title_id: String,
}

/// The episodes of a title, by number.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Episodes {
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Episode {
    pub id: String,
    pub number: u32,
    /// Empty: no name of its own.
    pub name: String,
    /// `none`, `processing` or `ready` (can be watched).
    pub video: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateTitleArgs {
    /// 1 to 200 characters; no two titles share a name in any case.
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateEpisodeArgs {
    pub title_id: String,
    /// 0 to 9999, unique in the title. A film is episode 1.
    pub number: u32,
    /// At most 200 characters; unset: none.
    pub name: Option<String>,
}

/// What was created.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Created {
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubmitArgs {
    pub episode_id: String,
    /// The FileVFD of the video file.
    pub file: ReadVfd<Grant>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Submitted {
    pub submission_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubmissionArgs {
    /// The submission's ID.
    pub id: String,
}

/// Where a submission is.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SubmissionStatus {
    /// `receiving`, `queued`, `packaging`, `ready`, `refused` or `failed`.
    pub state: String,
    /// The stream agent's last word while packaging.
    pub progress: String,
    /// Why it was refused or failed; empty otherwise.
    pub reason: String,
}
