//! `torrents`: the torrents of the torrent manager.

use super::dto::{
    AddTorrentArgs, Added, CopiedFileDto, CopyArgs, CopyIdArgs, CopyStartedDto, CopyStatus, Done,
    HashesArgs, InfoHashArgs, RemoveTorrentsArgs, Torrent, TorrentFileDto, TorrentFiles,
    Torrents as TorrentsDto,
};
use crate::error::Error;
use crate::model::{AddOptions, InfoHash, ManageAction, ManageKind, TorrentSource};
use crate::services::copy::{CopyFiles, CopyService, GetCopy};
use crate::services::source::{Classified, Classify, SourceService};
use crate::services::torrent::{
    AddArbitrary, AddKnown, GetDetail, ListTorrents, Manage as ManageTorrents, TorrentService,
};
use crate::services::{AddArbitraryRule, AddKnownRule, Base, Manage};
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::permits;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;
use url::Url;
use uuid::Uuid;

const LIST: &str = "list";
const ADD: &str = "add";
const START: &str = "start";
const STOP: &str = "stop";
const REMOVE: &str = "remove";
const FILES: &str = "files";
const COPY: &str = "copy";
const COPY_STATUS: &str = "copy_status";

pub struct Torrents {
    torrents: TorrentService,
    sources: SourceService,
    copies: CopyService,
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

/// The info-hashes `hashes`; `invalid input` for a malformed one.
fn info_hashes(hashes: &[String]) -> Result<Vec<InfoHash>, ToolError> {
    hashes
        .iter()
        .map(|hash| InfoHash::parse(hash).ok_or_else(|| ToolError::new("invalid input")))
        .collect()
}

impl Torrents {
    pub fn new(
        torrents: TorrentService,
        sources: SourceService,
        copies: CopyService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            torrents,
            sources,
            copies,
            resolver,
            ops: vec![
                OpSpec::new(
                    LIST,
                    "Every torrent, newest first, and whether the torrent agent is connected.",
                    Effect::Read,
                )
                .output::<TorrentsDto>(),
                OpSpec::new(
                    ADD,
                    "Add a torrent from a `.torrent` URL or a magnet link.",
                    Effect::Create,
                )
                .input::<AddTorrentArgs>()
                .output::<Added>(),
                OpSpec::new(START, "Start torrents.", Effect::Update)
                    .input::<HashesArgs>()
                    .output::<Done>(),
                OpSpec::new(STOP, "Stop torrents.", Effect::Update)
                    .input::<HashesArgs>()
                    .output::<Done>(),
                OpSpec::new(
                    REMOVE,
                    "Remove torrents, and their files if `delete_files` is true.",
                    Effect::Destroy,
                )
                .input::<RemoveTorrentsArgs>()
                .output::<Done>(),
                OpSpec::new(
                    FILES,
                    "The files of one torrent, with the index `copy` takes.",
                    Effect::Read,
                )
                .input::<InfoHashArgs>()
                .output::<TorrentFiles>(),
                OpSpec::new(
                    COPY,
                    "Copy downloaded files of a torrent into the directory a write grant from \
                     files.grant names, keeping the torrent's folders. Returns at once with where \
                     each file will be stored; you are told when the copy ends. The torrent is \
                     not changed.",
                    Effect::Create,
                )
                .input::<CopyArgs>()
                .output::<CopyStartedDto>(),
                OpSpec::new(
                    COPY_STATUS,
                    "How far a copy is: its state and the bytes uploaded.",
                    Effect::Read,
                )
                .input::<CopyIdArgs>()
                .output::<CopyStatus>(),
            ],
        }
    }

    #[tracing::instrument(skip_all)]
    async fn files(&self, caller: &Caller, args: InfoHashArgs) -> Result<Value, ToolError> {
        let info_hash =
            InfoHash::parse(&args.info_hash).ok_or_else(|| ToolError::new("invalid input"))?;
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let detail = self
            .torrents
            .process(GetDetail { guard, info_hash })
            .await
            .map_err(tool_error)?;
        encode(TorrentFiles {
            files: detail
                .files
                .into_iter()
                .map(|file| TorrentFileDto {
                    index: file.index,
                    path: file.name,
                    size: file.size,
                    complete: file.progress >= 1.0,
                })
                .collect(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn copy(&self, caller: &Caller, args: CopyArgs) -> Result<Value, ToolError> {
        let info_hash =
            InfoHash::parse(&args.info_hash).ok_or_else(|| ToolError::new("invalid input"))?;
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let started = self
            .copies
            .process(CopyFiles {
                guard,
                info_hash,
                indexes: args.files,
                grant: args.grant,
            })
            .await
            .map_err(tool_error)?;
        encode(CopyStartedDto {
            copy_id: started.id.to_string(),
            files: started
                .files
                .into_iter()
                .map(|file| CopiedFileDto {
                    index: file.index,
                    path: file.path,
                })
                .collect(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn copy_status(&self, caller: &Caller, args: CopyIdArgs) -> Result<Value, ToolError> {
        let id = Uuid::parse_str(&args.copy_id).map_err(|_| ToolError::new("invalid input"))?;
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let copy = self
            .copies
            .process(GetCopy { guard, id })
            .await
            .map_err(tool_error)?;
        encode(CopyStatus {
            state: copy.state.as_str().to_owned(),
            bytes_done: copy.bytes_done,
            bytes_total: copy.bytes_total,
            failure: copy.failure.map(|reason| reason.sentence().to_owned()),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn list(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let list = self
            .torrents
            .process(ListTorrents { guard })
            .await
            .map_err(tool_error)?;
        encode(TorrentsDto {
            agent_connected: list.agent.connected,
            torrents: list
                .torrents
                .into_iter()
                .map(|item| {
                    let torrent = &item.torrent;
                    Torrent {
                        info_hash: torrent.info_hash.to_string(),
                        name: torrent.name.clone(),
                        state: format!("{:?}", torrent.state),
                        progress: torrent.progress,
                        size: torrent.size,
                        category: torrent.category.clone(),
                        tags: torrent.tags.clone(),
                        added_at: torrent.added_at,
                    }
                })
                .collect(),
        })
    }

    /// Add as the gRPC handler does: a URL on a known source needs
    /// `torrents.add`, any other one `torrents.add_arbitrary`.
    #[tracing::instrument(skip_all)]
    async fn add(&self, caller: &Caller, args: AddTorrentArgs) -> Result<Value, ToolError> {
        let url = Url::parse(args.url.trim()).map_err(|_| ToolError::new("invalid input"))?;
        let options = AddOptions {
            category: args.category.unwrap_or_default(),
            tags: args.tags.unwrap_or_default(),
            stopped: args.stopped.unwrap_or(false),
            ..AddOptions::default()
        };
        let classified = self
            .sources
            .process(Classify { url })
            .await
            .map_err(tool_error)?;
        match classified {
            Classified::Known(url) => {
                let guard =
                    guard::<_, AddKnownRule>(&self.resolver, caller.clone(), Organization).await?;
                self.torrents
                    .process(AddKnown {
                        guard,
                        url,
                        options,
                    })
                    .await
                    .map_err(tool_error)?;
            }
            Classified::Arbitrary(url) => {
                let guard =
                    guard::<_, AddArbitraryRule>(&self.resolver, caller.clone(), Organization)
                        .await?;
                self.torrents
                    .process(AddArbitrary {
                        guard,
                        source: TorrentSource::Url(url.into()),
                        options,
                    })
                    .await
                    .map_err(tool_error)?;
            }
        }
        encode(Added { added: true })
    }

    #[tracing::instrument(skip_all)]
    async fn manage(
        &self,
        caller: &Caller,
        hashes: &[String],
        kind: ManageKind,
    ) -> Result<Value, ToolError> {
        let action = ManageAction {
            hashes: info_hashes(hashes)?,
            kind,
        };
        let guard = guard::<_, Manage>(&self.resolver, caller.clone(), Organization).await?;
        self.torrents
            .process(ManageTorrents { guard, action })
            .await
            .map_err(tool_error)?;
        encode(Done { ok: true })
    }
}

impl Toolset for Torrents {
    fn namespace(&self) -> &'static str {
        "torrents"
    }

    fn description(&self) -> &'static str {
        "The torrents of the torrent manager's qBittorrent."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// Every rule includes [`Base`], and `files`, `copy` and
    /// `copy_status` need nothing more. `add` is listed for a caller who
    /// may add from a known source: whether a URL is one is known only
    /// once it is given.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            if !permits::<_, Base>(&self.resolver, caller, Organization).await? {
                return Ok(Vec::new());
            }
            let mut ops = vec![LIST, FILES, COPY, COPY_STATUS];
            if permits::<_, AddKnownRule>(&self.resolver, caller, Organization).await? {
                ops.push(ADD);
            }
            if permits::<_, Manage>(&self.resolver, caller, Organization).await? {
                ops.extend([START, STOP, REMOVE]);
            }
            Ok(ops)
        })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                LIST => self.list(caller).await,
                ADD => self.add(caller, decode(args)?).await,
                FILES => self.files(caller, decode(args)?).await,
                COPY => self.copy(caller, decode(args)?).await,
                COPY_STATUS => self.copy_status(caller, decode(args)?).await,
                START => {
                    let args: HashesArgs = decode(args)?;
                    self.manage(caller, &args.hashes, ManageKind::Start).await
                }
                STOP => {
                    let args: HashesArgs = decode(args)?;
                    self.manage(caller, &args.hashes, ManageKind::Stop).await
                }
                REMOVE => {
                    let args: RemoveTorrentsArgs = decode(args)?;
                    let kind = ManageKind::Delete {
                        delete_files: args.delete_files.unwrap_or(false),
                    };
                    self.manage(caller, &args.hashes, kind).await
                }
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
