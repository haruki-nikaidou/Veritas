//! `torrents`: the torrents of the torrent manager.

use super::dto::{
    AddTorrentArgs, Added, CopiedFileDto, CopyArgs, CopyIdArgs, CopyStartedDto, CopyStatus, Done,
    HashesArgs, InfoHashArgs, RemoveTorrentsArgs, SearchArgs, Torrent, TorrentFileDto,
    TorrentFiles, Torrents as TorrentsDto,
};
use crate::entities::db::category::CategoryId;
use crate::error::Error;
use crate::model::{AddOptions, InfoHash, ManageAction, ManageKind, TorrentSource};
use crate::services::category::{CategoryService, ListCategories};
use crate::services::copy::{CopyFiles, CopyService, GetCopy};
use crate::services::hub::AgentStatus;
use crate::services::source::{Classified, Classify, SourceService};
use crate::services::torrent::{
    AddArbitrary, AddKnown, FindTorrents, GetDetail, ListTorrents, Manage as ManageTorrents,
    TorrentItem, TorrentService,
};
use crate::services::{AddArbitraryRule, AddKnownRule, Base, Manage};
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::permits;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;
use std::collections::HashMap;
use url::Url;
use uuid::Uuid;

const LIST: &str = "list";
const SEARCH: &str = "search";
const ADD: &str = "add";
const START: &str = "start";
const STOP: &str = "stop";
const REMOVE: &str = "remove";
const FILES: &str = "files";
const COPY: &str = "copy";
const COPY_STATUS: &str = "copy_status";

/// How many torrents `search` returns without a `limit`, and at most.
const DEFAULT_SEARCH_LIMIT: u32 = 20;
const MAX_SEARCH_LIMIT: u32 = 100;

pub struct Torrents {
    torrents: TorrentService,
    categories: CategoryService,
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

/// `item` as a model sees it, its category named by `categories`.
fn torrent(item: TorrentItem, categories: &HashMap<CategoryId, String>) -> Torrent {
    let TorrentItem {
        torrent,
        title,
        category_id,
        attributes,
    } = item;
    Torrent {
        info_hash: torrent.info_hash.to_string(),
        name: torrent.name.clone(),
        title,
        category: category_id.and_then(|id| categories.get(&id).cloned()),
        attributes,
        state: format!("{:?}", torrent.state),
        progress: torrent.progress,
        size: torrent.size,
        qb_category: torrent.category.clone(),
        tags: torrent.tags.clone(),
        added_at: torrent.added_at,
    }
}

impl Torrents {
    pub fn new(
        torrents: TorrentService,
        categories: CategoryService,
        sources: SourceService,
        copies: CopyService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            torrents,
            categories,
            sources,
            copies,
            resolver,
            ops: vec![
                OpSpec::new(
                    SEARCH,
                    "Find torrents by a fuzzy search over their names, titles, categories and \
                     attributes: typos and the beginning of a word match. Best match first, with \
                     the same fields as `list`. Use this to find a torrent whose info-hash you do \
                     not have.",
                    Effect::Read,
                )
                .input::<SearchArgs>()
                .output::<TorrentsDto>(),
                OpSpec::new(
                    LIST,
                    "Every torrent, newest first, with the title, category and attributes \
                     members gave it, and whether the torrent agent is connected. To find a \
                     particular torrent, use `search` instead.",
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

    /// The name of every category, by ID.
    async fn category_names(
        &self,
        caller: &Caller,
    ) -> Result<HashMap<CategoryId, String>, ToolError> {
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let categories = self
            .categories
            .process(ListCategories { guard })
            .await
            .map_err(tool_error)?;
        Ok(categories
            .into_iter()
            .map(|category| (category.id, category.name))
            .collect())
    }

    /// The result of `list` and `search`.
    async fn listed(
        &self,
        caller: &Caller,
        agent: AgentStatus,
        items: Vec<TorrentItem>,
    ) -> Result<Value, ToolError> {
        let categories = self.category_names(caller).await?;
        encode(TorrentsDto {
            agent_connected: agent.connected,
            torrents: items
                .into_iter()
                .map(|item| torrent(item, &categories))
                .collect(),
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
        self.listed(caller, list.agent, list.torrents).await
    }

    #[tracing::instrument(skip_all)]
    async fn search(&self, caller: &Caller, args: SearchArgs) -> Result<Value, ToolError> {
        let limit = match args.limit.unwrap_or(DEFAULT_SEARCH_LIMIT) {
            limit @ 1..=MAX_SEARCH_LIMIT => limit,
            _ => return Err(ToolError::new("invalid input")),
        };
        let guard = guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?;
        let found = self
            .torrents
            .process(FindTorrents {
                guard,
                query: args.query,
                limit: usize::try_from(limit).unwrap_or(usize::MAX),
            })
            .await
            .map_err(tool_error)?;
        self.listed(caller, found.agent, found.torrents).await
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
        "The torrents of the torrent manager's qBittorrent. Find a torrent with `search` unless \
         you already have its info-hash."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// Every rule includes [`Base`], and `search`, `files`, `copy` and
    /// `copy_status` need nothing more. `add` is listed for a caller who
    /// may add from a known source: whether a URL is one is known only
    /// once it is given.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            if !permits::<_, Base>(&self.resolver, caller, Organization).await? {
                return Ok(Vec::new());
            }
            let mut ops = vec![SEARCH, LIST, FILES, COPY, COPY_STATUS];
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
                SEARCH => self.search(caller, decode(args)?).await,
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
