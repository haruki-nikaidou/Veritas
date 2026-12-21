//! `stream`: the streaming platform's library, and submitting videos to
//! it. Nothing here deletes: titles, episodes, videos and subtitles are
//! deleted in the web app only.

use super::dto::{
    CreateEpisodeArgs, CreateTitleArgs, Created, Episode, Episodes, SubmissionArgs,
    SubmissionStatus, SubmitArgs, Submitted, Title, TitleIdArgs, Titles,
};
use crate::entities::db::episode::EpisodeId;
use crate::entities::db::submission::SubmissionState;
use crate::entities::db::title::TitleId;
use crate::error::Error;
use crate::services::library::{
    CreateEpisode, CreateTitle, GetTitle, LibraryService, ListTitles, VideoState,
};
use crate::services::submission::{GetSubmission, SubmissionService, Submit};
use crate::services::{Base, BaseGuard, Manage, ManageGuard};
use ai_toolset::{Effect, NoArgs, OnOrganization, Operation, Operations, ToolError, Toolbox};
use base::ai::id;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;

/// The streaming platform as a toolset. [`Base`] reads the library;
/// [`Manage`] also adds to it and submits.
pub struct Stream {
    library: LibraryService,
    submissions: SubmissionService,
    resolver: PermissionResolver,
}

/// What a model is told about `error`: its own words, but for an internal
/// one.
fn tool_error(error: Error) -> ToolError {
    match error {
        Error::Internal(error) | Error::Storage(service_storage::error::Error::Internal(error)) => {
            error.into()
        }
        error => ToolError::new(error.to_string()),
    }
}

const fn video_name(video: VideoState) -> &'static str {
    match video {
        VideoState::None => "none",
        VideoState::Processing => "processing",
        VideoState::Ready => "ready",
    }
}

impl Stream {
    pub const fn new(
        library: LibraryService,
        submissions: SubmissionService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            library,
            submissions,
            resolver,
        }
    }
}

impl Toolbox for Stream {
    const NAMESPACE: &'static str = "stream";
    const DESCRIPTION: &'static str =
        "The streaming platform's library of titles and episodes, and the videos submitted to it.";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<ListTitlesOp>()
            .with::<EpisodesOp>()
            .with::<CreateTitleOp>()
            .with::<CreateEpisodeOp>()
            .with::<SubmitOp>()
            .with::<SubmissionOp>()
    }
}

/// `titles`: every title.
struct ListTitlesOp;

impl Operation<Stream> for ListTitlesOp {
    const NAME: &'static str = "titles";
    const DESCRIPTION: &'static str = "Every title of the library, by name.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = Titles;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(stream: &Stream, guard: BaseGuard, _: NoArgs) -> Result<Titles, ToolError> {
        let titles = stream
            .library
            .process(ListTitles { guard })
            .await
            .map_err(tool_error)?;
        Ok(Titles {
            titles: titles
                .into_iter()
                .map(|title| Title {
                    id: title.id.0.to_string(),
                    name: title.name,
                })
                .collect(),
        })
    }
}

/// `episodes`: the episodes of one title.
struct EpisodesOp;

impl Operation<Stream> for EpisodesOp {
    const NAME: &'static str = "episodes";
    const DESCRIPTION: &'static str =
        "The episodes of one title, by number, and whether each can be watched.";
    const EFFECT: Effect = Effect::Read;
    type Args = TitleIdArgs;
    type Output = Episodes;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        stream: &Stream,
        guard: BaseGuard,
        args: TitleIdArgs,
    ) -> Result<Episodes, ToolError> {
        let title = TitleId(id(&args.title_id)?);
        let (_, episodes) = stream
            .library
            .process(GetTitle { guard, id: title })
            .await
            .map_err(tool_error)?;
        Ok(Episodes {
            episodes: episodes
                .into_iter()
                .map(|view| Episode {
                    id: view.episode.id.0.to_string(),
                    number: u32::try_from(view.episode.number).unwrap_or(0),
                    name: view.episode.name,
                    video: video_name(view.video).to_owned(),
                })
                .collect(),
        })
    }
}

/// `create_title`: adds a title.
struct CreateTitleOp;

impl Operation<Stream> for CreateTitleOp {
    const NAME: &'static str = "create_title";
    const DESCRIPTION: &'static str =
        "Add a title to the library: a film, or a season of a series.";
    const EFFECT: Effect = Effect::Create;
    type Args = CreateTitleArgs;
    type Output = Created;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: CreateTitleArgs,
    ) -> Result<Created, ToolError> {
        let title = stream
            .library
            .process(CreateTitle {
                guard,
                name: args.name,
            })
            .await
            .map_err(tool_error)?;
        Ok(Created {
            id: title.id.0.to_string(),
        })
    }
}

/// `create_episode`: adds an episode to a title.
struct CreateEpisodeOp;

impl Operation<Stream> for CreateEpisodeOp {
    const NAME: &'static str = "create_episode";
    const DESCRIPTION: &'static str = "Add an episode to a title. A film is episode 1.";
    const EFFECT: Effect = Effect::Create;
    type Args = CreateEpisodeArgs;
    type Output = Created;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: CreateEpisodeArgs,
    ) -> Result<Created, ToolError> {
        let title = TitleId(id(&args.title_id)?);
        let episode = stream
            .library
            .process(CreateEpisode {
                guard,
                title,
                number: args.number,
                name: args.name.unwrap_or_default(),
            })
            .await
            .map_err(tool_error)?;
        Ok(Created {
            id: episode.episode.id.0.to_string(),
        })
    }
}

/// `submit`: submits a video file as an episode's video.
struct SubmitOp;

impl Operation<Stream> for SubmitOp {
    const NAME: &'static str = "submit";
    const DESCRIPTION: &'static str = "Submit one video file, the FileVFD `file`, as an episode's video. It must \
         be Matroska or MP4 with one AV1 video stream and \
         FLAC, AAC or Opus audio. Returns at once; you are told when it is ready or \
         why it was refused. Keep the file until then.";
    const EFFECT: Effect = Effect::Create;
    type Args = SubmitArgs;
    type Output = Submitted;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: SubmitArgs,
    ) -> Result<Submitted, ToolError> {
        let episode = EpisodeId(id(&args.episode_id)?);
        let submission = stream
            .submissions
            .process(Submit {
                guard,
                episode,
                grant: args.file.0,
            })
            .await
            .map_err(tool_error)?;
        Ok(Submitted {
            submission_id: submission.id.to_string(),
        })
    }
}

/// `submission`: where a submission is.
struct SubmissionOp;

impl Operation<Stream> for SubmissionOp {
    const NAME: &'static str = "submission";
    const DESCRIPTION: &'static str = "Where a submission is: its state, the stream agent's progress, and why it \
         was refused or failed.";
    const EFFECT: Effect = Effect::Read;
    type Args = SubmissionArgs;
    type Output = SubmissionStatus;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: SubmissionArgs,
    ) -> Result<SubmissionStatus, ToolError> {
        let submission = id(&args.id)?;
        let row = stream
            .submissions
            .process(GetSubmission {
                guard,
                id: submission,
            })
            .await
            .map_err(tool_error)?;
        let reason = match (row.state, row.refusal, row.failure) {
            (SubmissionState::Refused, Some(refusal), _) => refusal.sentence(&row.refusal_detail),
            (SubmissionState::Failed, _, Some(failure)) => failure.sentence().to_owned(),
            _ => String::new(),
        };
        Ok(SubmissionStatus {
            state: row.state.as_str().to_owned(),
            progress: row.progress,
            reason,
        })
    }
}
