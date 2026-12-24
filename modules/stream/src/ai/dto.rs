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
    /// Unset when unknown.
    pub year: Option<i32>,
    /// Empty: none.
    pub category: String,
    pub tags: Vec<String>,
    /// `pending`, `matched`, `unmatched` or `manual`.
    pub match_state: String,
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
    /// The subtitles added to it, by language and label. Those inside the
    /// video file are not kept.
    pub subtitles: Vec<Subtitle>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Subtitle {
    /// A language tag, such as `ja` or `en-US`.
    pub language: String,
    /// What the player lists it as.
    pub label: String,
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
pub struct AddSubtitleArgs {
    pub episode_id: String,
    /// The FileVFD of the subtitle file.
    pub file: ReadVfd<Grant>,
    /// The subtitle's language tag: `ja`, `en-US`, `zh-Hant`.
    pub language: String,
    /// What the player lists it as, 1 to 100 characters.
    pub label: String,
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

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchMetadataArgs {
    /// `anidb` or `tmdb`.
    pub provider: String,
    /// 1 to 100 characters of the work's name.
    pub query: String,
}

/// The entries found.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Candidates {
    pub candidates: Vec<CandidateDto>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CandidateDto {
    /// What `fetch_metadata` and `link_title` take.
    pub reference: String,
    pub name: String,
    pub original_name: String,
    /// Unset when unknown.
    pub year: Option<i32>,
    /// `anime`, `tv` or `movie`.
    pub kind: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MetadataRefArgs {
    /// `anidb` or `tmdb`.
    pub provider: String,
    /// AniDB: the anime's ID; TMDB: `movie/<id>`, `tv/<id>` (its first
    /// season) or `tv/<id>/<season>`.
    pub reference: String,
}

/// A provider's entry.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Metadata {
    pub name: String,
    pub original_name: String,
    pub synopsis: String,
    /// Unset when unknown.
    pub year: Option<i32>,
    /// Other names.
    pub aliases: Vec<String>,
    pub suggested_category: String,
    pub suggested_tags: Vec<String>,
    pub episodes: Vec<EpisodeName>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EpisodeName {
    pub number: u32,
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LinkTitleArgs {
    pub title_id: String,
    /// `anidb` or `tmdb`.
    pub provider: String,
    /// As `fetch_metadata` takes it.
    pub reference: String,
}

/// How the title stands after linking.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Linked {
    /// `matched`.
    pub state: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateTitleArgs {
    pub title_id: String,
    /// 1 to 200 characters; no two titles share a name in any case.
    pub name: Option<String>,
    /// At most 200 characters.
    pub original_name: Option<String>,
    /// At most 5000 characters.
    pub synopsis: Option<String>,
    /// 1870 to 2200.
    pub year: Option<i32>,
    /// At most 40 characters; empty: none.
    pub category: Option<String>,
    /// Replaces every tag: at most 30, each 1 to 40 characters without `,`.
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateEpisodeArgs {
    pub episode_id: String,
    /// 0 to 9999, unique in the title.
    pub number: Option<u32>,
    /// At most 200 characters; empty: none.
    pub name: Option<String>,
}

/// The episode as it is now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdatedEpisode {
    pub id: String,
    pub number: u32,
    /// Empty: no name of its own.
    pub name: String,
}
