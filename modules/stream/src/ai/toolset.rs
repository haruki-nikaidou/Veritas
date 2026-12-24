//! `stream`: the streaming platform's library and its metadata, and adding
//! videos and subtitles to it. Nothing here deletes: titles, episodes,
//! videos and subtitles are deleted in the web app only.

use super::dto::{
    AddSubtitleArgs, CandidateDto, Candidates, CreateEpisodeArgs, CreateTitleArgs, Created,
    Episode, EpisodeName, Episodes, LinkTitleArgs, Linked, Metadata, MetadataRefArgs,
    SearchMetadataArgs, SubmissionArgs, SubmissionStatus, SubmitArgs, Submitted, Subtitle, Title,
    TitleIdArgs, Titles, UpdateEpisodeArgs, UpdateTitleArgs, UpdatedEpisode,
};
use crate::entities::db::episode::EpisodeId;
use crate::entities::db::submission::SubmissionState;
use crate::entities::db::title::{TitleEntity, TitleId};
use crate::entities::db::title_source::Provider;
use crate::error::Error;
use crate::services::library::{
    CreateEpisode, CreateTitle, LibraryService, ListSubtitledEpisodes, ListTitles, UpdateEpisode,
    UpdateTitle, VideoState,
};
use crate::services::metadata::{FetchMetadata, LinkTitle, MetadataService, SearchMetadata};
use crate::services::submission::{GetSubmission, SubmissionService, Submit};
use crate::services::subtitle::AddGrantedSubtitle;
use crate::services::{Base, BaseGuard, Manage, ManageGuard};
use ai_toolset::{Effect, NoArgs, OnOrganization, Operation, Operations, ToolError, Toolbox};
use base::ai::id;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;

/// The streaming platform as a toolset. [`Base`] reads the library;
/// [`Manage`] also adds to it, describes its titles and submits.
pub struct Stream {
    library: LibraryService,
    submissions: SubmissionService,
    metadata: MetadataService,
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

/// The provider a model named.
fn provider(name: &str) -> Result<Provider, ToolError> {
    Provider::parse(name).ok_or_else(|| ToolError::new("provider must be anidb or tmdb"))
}

impl From<TitleEntity> for Title {
    fn from(title: TitleEntity) -> Self {
        Self {
            id: title.id.0.to_string(),
            name: title.name,
            year: title.year,
            category: title.category,
            tags: title.tags,
            match_state: title.match_state.as_str().to_owned(),
        }
    }
}

impl Stream {
    pub const fn new(
        library: LibraryService,
        submissions: SubmissionService,
        metadata: MetadataService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            library,
            submissions,
            metadata,
            resolver,
        }
    }
}

impl Toolbox for Stream {
    const NAMESPACE: &'static str = "stream";
    const DESCRIPTION: &'static str = "The streaming platform's library of titles and episodes, their metadata at AniDB and TMDB, and the videos and subtitles added to it.";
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
            .with::<AddSubtitleOp>()
            .with::<SearchMetadataOp>()
            .with::<FetchMetadataOp>()
            .with::<LinkTitleOp>()
            .with::<UpdateTitleOp>()
            .with::<UpdateEpisodeOp>()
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
            titles: titles.into_iter().map(Title::from).collect(),
        })
    }
}

/// `episodes`: the episodes of one title.
struct EpisodesOp;

impl Operation<Stream> for EpisodesOp {
    const NAME: &'static str = "episodes";
    const DESCRIPTION: &'static str =
        "The episodes of one title, by number: whether each can be watched, and its subtitles.";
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
        let episodes = stream
            .library
            .process(ListSubtitledEpisodes { guard, title })
            .await
            .map_err(tool_error)?;
        Ok(Episodes {
            episodes: episodes
                .into_iter()
                .map(|listed| Episode {
                    id: listed.episode.episode.id.0.to_string(),
                    number: u32::try_from(listed.episode.episode.number).unwrap_or(0),
                    name: listed.episode.episode.name,
                    video: video_name(listed.episode.video).to_owned(),
                    subtitles: listed
                        .subtitles
                        .into_iter()
                        .map(|subtitle| Subtitle {
                            language: subtitle.language,
                            label: subtitle.label,
                        })
                        .collect(),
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

/// `add_subtitle`: adds a subtitle file to an episode.
struct AddSubtitleOp;

impl Operation<Stream> for AddSubtitleOp {
    const NAME: &'static str = "add_subtitle";
    const DESCRIPTION: &'static str = "Add one subtitle file, the FileVFD `file`, to an episode, with or without a \
         video. It must be `.vtt` or `.ass`, UTF-8, at most 2 MiB. Of an `.ass` file only the \
         dialogue is kept, without styling. An episode takes several, and adding the same file \
         again adds it twice: `episodes` lists those it has. Only the web app removes one. It \
         can be chosen in the player as soon as this returns, and `file` is no longer needed.";
    const EFFECT: Effect = Effect::Create;
    type Args = AddSubtitleArgs;
    type Output = Created;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: AddSubtitleArgs,
    ) -> Result<Created, ToolError> {
        let episode = EpisodeId(id(&args.episode_id)?);
        let subtitle = stream
            .library
            .process(AddGrantedSubtitle {
                guard,
                episode,
                language: args.language,
                label: args.label,
                grant: args.file.0,
            })
            .await
            .map_err(tool_error)?;
        Ok(Created {
            id: subtitle.id.to_string(),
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

/// `search_metadata`: searches a provider.
struct SearchMetadataOp;

impl Operation<Stream> for SearchMetadataOp {
    const NAME: &'static str = "search_metadata";
    const DESCRIPTION: &'static str = "Search AniDB or TMDB by name for a work's metadata entry. Returns up to 20 \
         candidates; pass a candidate's `reference` to `fetch_metadata` or `link_title`.";
    const EFFECT: Effect = Effect::Read;
    type Args = SearchMetadataArgs;
    type Output = Candidates;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: SearchMetadataArgs,
    ) -> Result<Candidates, ToolError> {
        let provider = provider(&args.provider)?;
        let found = stream
            .metadata
            .process(SearchMetadata {
                guard,
                provider,
                query: args.query,
            })
            .await
            .map_err(tool_error)?;
        Ok(Candidates {
            candidates: found
                .into_iter()
                .map(|found| CandidateDto {
                    reference: found.reference,
                    name: found.name,
                    original_name: found.original_name,
                    year: found.year,
                    kind: found.kind.to_owned(),
                })
                .collect(),
        })
    }
}

/// `fetch_metadata`: reads a provider's entry.
struct FetchMetadataOp;

impl Operation<Stream> for FetchMetadataOp {
    const NAME: &'static str = "fetch_metadata";
    const DESCRIPTION: &'static str = "Read one AniDB or TMDB entry: names, synopsis, year, suggested category and \
         tags, episode names. A TMDB series reference is `tv/<id>/<season>`.";
    const EFFECT: Effect = Effect::Read;
    type Args = MetadataRefArgs;
    type Output = Metadata;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: MetadataRefArgs,
    ) -> Result<Metadata, ToolError> {
        let provider = provider(&args.provider)?;
        let entry = stream
            .metadata
            .process(FetchMetadata {
                guard,
                provider,
                reference: args.reference,
            })
            .await
            .map_err(tool_error)?;
        Ok(Metadata {
            name: entry.name,
            original_name: entry.original_name,
            synopsis: entry.synopsis,
            year: entry.year,
            aliases: entry.aliases,
            suggested_category: entry.suggested_category,
            suggested_tags: entry.suggested_tags,
            episodes: entry
                .episodes
                .into_iter()
                .map(|episode| EpisodeName {
                    number: episode.number,
                    name: episode.name,
                })
                .collect(),
        })
    }
}

/// `link_title`: links a title to a provider's entry.
struct LinkTitleOp;

impl Operation<Stream> for LinkTitleOp {
    const NAME: &'static str = "link_title";
    const DESCRIPTION: &'static str = "Link a title to an AniDB or TMDB entry: stores its synopsis, original name, \
         year and cover, and names the title's unnamed episodes. Category and tags are \
         not changed; set them with `update_title`.";
    const EFFECT: Effect = Effect::Update;
    type Args = LinkTitleArgs;
    type Output = Linked;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: LinkTitleArgs,
    ) -> Result<Linked, ToolError> {
        let title = TitleId(id(&args.title_id)?);
        let provider = provider(&args.provider)?;
        let linked = stream
            .metadata
            .process(LinkTitle {
                guard,
                title,
                provider,
                reference: args.reference,
            })
            .await
            .map_err(tool_error)?;
        Ok(Linked {
            state: linked.state.as_str().to_owned(),
        })
    }
}

/// `update_title`: changes what is known of a title.
struct UpdateTitleOp;

impl Operation<Stream> for UpdateTitleOp {
    const NAME: &'static str = "update_title";
    const DESCRIPTION: &'static str = "Change a title's name, original name, synopsis, year, category or tags. \
         Unset fields keep their value; `tags` replaces the whole list.";
    const EFFECT: Effect = Effect::Update;
    type Args = UpdateTitleArgs;
    type Output = Title;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: UpdateTitleArgs,
    ) -> Result<Title, ToolError> {
        let id = TitleId(id(&args.title_id)?);
        let current = stream.library.title(id).await.map_err(tool_error)?;
        let updated = stream
            .library
            .process(UpdateTitle {
                guard,
                id,
                name: args.name.unwrap_or(current.name),
                original_name: args.original_name.unwrap_or(current.original_name),
                synopsis: args.synopsis.unwrap_or(current.synopsis),
                year: args.year.or(current.year),
                category: args.category.unwrap_or(current.category),
                tags: args.tags.unwrap_or(current.tags),
            })
            .await
            .map_err(tool_error)?;
        Ok(updated.into())
    }
}

/// `update_episode`: renumbers and renames an episode.
struct UpdateEpisodeOp;

impl Operation<Stream> for UpdateEpisodeOp {
    const NAME: &'static str = "update_episode";
    const DESCRIPTION: &'static str = "Change an episode's number or name. Unset fields keep their value; an empty \
         `name` removes it. Its video and subtitles stay. A number another episode of the title \
         has is refused: to swap two, move one to a free number first.";
    const EFFECT: Effect = Effect::Update;
    type Args = UpdateEpisodeArgs;
    type Output = UpdatedEpisode;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        stream: &Stream,
        guard: ManageGuard,
        args: UpdateEpisodeArgs,
    ) -> Result<UpdatedEpisode, ToolError> {
        let id = EpisodeId(id(&args.episode_id)?);
        let current = stream.library.episode(id).await.map_err(tool_error)?;
        let updated = stream
            .library
            .process(UpdateEpisode {
                guard,
                id,
                number: args
                    .number
                    .unwrap_or_else(|| u32::try_from(current.number).unwrap_or(0)),
                name: args.name.unwrap_or(current.name),
            })
            .await
            .map_err(tool_error)?
            .episode;
        Ok(UpdatedEpisode {
            id: updated.id.0.to_string(),
            number: u32::try_from(updated.number).unwrap_or(0),
            name: updated.name,
        })
    }
}
