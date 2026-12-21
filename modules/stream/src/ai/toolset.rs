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
use crate::services::{Base, Manage};
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::{id, permits};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;

const TITLES: &str = "titles";
const EPISODES: &str = "episodes";
const CREATE_TITLE: &str = "create_title";
const CREATE_EPISODE: &str = "create_episode";
const SUBMIT: &str = "submit";
const SUBMISSION: &str = "submission";

/// The streaming platform as a toolset.
pub struct Stream {
    library: LibraryService,
    submissions: SubmissionService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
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
    pub fn new(
        library: LibraryService,
        submissions: SubmissionService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            library,
            submissions,
            resolver,
            ops: vec![
                OpSpec::new(TITLES, "Every title of the library, by name.", Effect::Read)
                    .output::<Titles>(),
                OpSpec::new(
                    EPISODES,
                    "The episodes of one title, by number, and whether each can be watched.",
                    Effect::Read,
                )
                .input::<TitleIdArgs>()
                .output::<Episodes>(),
                OpSpec::new(
                    CREATE_TITLE,
                    "Add a title to the library: a film, or a season of a series.",
                    Effect::Create,
                )
                .input::<CreateTitleArgs>()
                .output::<Created>(),
                OpSpec::new(
                    CREATE_EPISODE,
                    "Add an episode to a title. A film is episode 1.",
                    Effect::Create,
                )
                .input::<CreateEpisodeArgs>()
                .output::<Created>(),
                OpSpec::new(
                    SUBMIT,
                    "Submit one video file as an episode's video: a read grant from files.grant \
                     naming the file. It must be Matroska or MP4 with one AV1 video stream and \
                     FLAC, AAC or Opus audio. Returns at once; you are told when it is ready or \
                     why it was refused. Keep the file until then.",
                    Effect::Create,
                )
                .input::<SubmitArgs>()
                .output::<Submitted>(),
                OpSpec::new(
                    SUBMISSION,
                    "Where a submission is: its state, the stream agent's progress, and why it \
                     was refused or failed.",
                    Effect::Read,
                )
                .input::<SubmissionArgs>()
                .output::<SubmissionStatus>(),
            ],
        }
    }

    #[tracing::instrument(skip_all)]
    async fn titles(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let titles = self
            .library
            .process(ListTitles { guard })
            .await
            .map_err(tool_error)?;
        encode(Titles {
            titles: titles
                .into_iter()
                .map(|title| Title {
                    id: title.id.0.to_string(),
                    name: title.name,
                })
                .collect(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn episodes(&self, caller: &Caller, args: TitleIdArgs) -> Result<Value, ToolError> {
        let title = TitleId(id(&args.title_id)?);
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let (_, episodes) = self
            .library
            .process(GetTitle { guard, id: title })
            .await
            .map_err(tool_error)?;
        encode(Episodes {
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

    #[tracing::instrument(skip_all)]
    async fn create_title(
        &self,
        caller: &Caller,
        args: CreateTitleArgs,
    ) -> Result<Value, ToolError> {
        let guard = guard::<_, Manage>(&self.resolver, caller.clone(), Organization).await?;
        let title = self
            .library
            .process(CreateTitle {
                guard,
                name: args.name,
            })
            .await
            .map_err(tool_error)?;
        encode(Created {
            id: title.id.0.to_string(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn create_episode(
        &self,
        caller: &Caller,
        args: CreateEpisodeArgs,
    ) -> Result<Value, ToolError> {
        let title = TitleId(id(&args.title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller.clone(), Organization).await?;
        let episode = self
            .library
            .process(CreateEpisode {
                guard,
                title,
                number: args.number,
                name: args.name.unwrap_or_default(),
            })
            .await
            .map_err(tool_error)?;
        encode(Created {
            id: episode.episode.id.0.to_string(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn submit(&self, caller: &Caller, args: SubmitArgs) -> Result<Value, ToolError> {
        let episode = EpisodeId(id(&args.episode_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller.clone(), Organization).await?;
        let submission = self
            .submissions
            .process(Submit {
                guard,
                episode,
                grant: args.grant,
            })
            .await
            .map_err(tool_error)?;
        encode(Submitted {
            submission_id: submission.id.to_string(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn submission(&self, caller: &Caller, args: SubmissionArgs) -> Result<Value, ToolError> {
        let submission = id(&args.id)?;
        let guard = guard::<_, Manage>(&self.resolver, caller.clone(), Organization).await?;
        let row = self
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
        encode(SubmissionStatus {
            state: row.state.as_str().to_owned(),
            progress: row.progress,
            reason,
        })
    }
}

impl Toolset for Stream {
    fn namespace(&self) -> &'static str {
        "stream"
    }

    fn description(&self) -> &'static str {
        "The streaming platform's library of titles and episodes, and the videos submitted to it."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// [`Base`] reads the library; [`Manage`] also adds to it and submits.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            if !permits::<_, Base>(&self.resolver, caller, Organization).await? {
                return Ok(Vec::new());
            }
            let mut ops = vec![TITLES, EPISODES];
            if permits::<_, Manage>(&self.resolver, caller, Organization).await? {
                ops.extend([CREATE_TITLE, CREATE_EPISODE, SUBMIT, SUBMISSION]);
            }
            Ok(ops)
        })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                TITLES => self.titles(caller).await,
                EPISODES => self.episodes(caller, decode(args)?).await,
                CREATE_TITLE => self.create_title(caller, decode(args)?).await,
                CREATE_EPISODE => self.create_episode(caller, decode(args)?).await,
                SUBMIT => self.submit(caller, decode(args)?).await,
                SUBMISSION => self.submission(caller, decode(args)?).await,
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
