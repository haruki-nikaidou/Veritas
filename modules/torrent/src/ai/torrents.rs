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
use crate::services::{
    AddArbitraryRule, AddKnownGuard, AddKnownRule, Base, BaseGuard, Manage, ManageGuard,
};
use ai_toolset::{Effect, NoArgs, OnOrganization, Operation, Operations, ToolError, Toolbox};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use std::collections::HashMap;
use url::Url;
use uuid::Uuid;

/// How many torrents `search` returns without a `limit`, and at most.
const DEFAULT_SEARCH_LIMIT: u32 = 20;
const MAX_SEARCH_LIMIT: u32 = 100;

pub struct Torrents {
    torrents: TorrentService,
    categories: CategoryService,
    sources: SourceService,
    copies: CopyService,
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
        }
    }

    /// The name of every category, by ID.
    async fn category_names(
        &self,
        caller: Caller,
    ) -> Result<HashMap<CategoryId, String>, ToolError> {
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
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
        caller: Caller,
        agent: AgentStatus,
        items: Vec<TorrentItem>,
    ) -> Result<TorrentsDto, ToolError> {
        let categories = self.category_names(caller).await?;
        Ok(TorrentsDto {
            agent_connected: agent.connected,
            torrents: items
                .into_iter()
                .map(|item| torrent(item, &categories))
                .collect(),
        })
    }

    /// `start`, `stop` and `remove`: `kind` on the torrents `hashes`.
    async fn manage(
        &self,
        guard: ManageGuard,
        hashes: &[String],
        kind: ManageKind,
    ) -> Result<Done, ToolError> {
        let action = ManageAction {
            hashes: info_hashes(hashes)?,
            kind,
        };
        self.torrents
            .process(ManageTorrents { guard, action })
            .await
            .map_err(tool_error)?;
        Ok(Done { ok: true })
    }
}

impl Toolbox for Torrents {
    const NAMESPACE: &'static str = "torrents";
    const DESCRIPTION: &'static str = "The torrents of the torrent manager's qBittorrent. Find a \
         torrent with `search` unless you already have its info-hash.";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<Search>()
            .with::<List>()
            .with::<Add>()
            .with::<Start>()
            .with::<Stop>()
            .with::<Remove>()
            .with::<Files>()
            .with::<Copy>()
            .with::<CopyStatusOp>()
    }
}

/// `search`: torrents matching a fuzzy query.
struct Search;

impl Operation<Torrents> for Search {
    const NAME: &'static str = "search";
    const DESCRIPTION: &'static str = "Find torrents by a fuzzy search over their names, titles, \
         categories and attributes: typos and the beginning of a word match. Best match first, \
         with the same fields as `list`. Use this to find a torrent whose info-hash you do not \
         have.";
    const EFFECT: Effect = Effect::Read;
    type Args = SearchArgs;
    type Output = TorrentsDto;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        torrents: &Torrents,
        guard: BaseGuard,
        args: SearchArgs,
    ) -> Result<TorrentsDto, ToolError> {
        let limit = match args.limit.unwrap_or(DEFAULT_SEARCH_LIMIT) {
            limit @ 1..=MAX_SEARCH_LIMIT => limit,
            _ => return Err(ToolError::new("invalid input")),
        };
        let caller = guard.subject().caller.clone();
        let found = torrents
            .torrents
            .process(FindTorrents {
                guard,
                query: args.query,
                limit: usize::try_from(limit).unwrap_or(usize::MAX),
            })
            .await
            .map_err(tool_error)?;
        torrents.listed(caller, found.agent, found.torrents).await
    }
}

/// `list`: every torrent.
struct List;

impl Operation<Torrents> for List {
    const NAME: &'static str = "list";
    const DESCRIPTION: &'static str = "Every torrent, newest first, with the title, category and \
         attributes members gave it, and whether the torrent agent is connected. To find a \
         particular torrent, use `search` instead.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = TorrentsDto;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        torrents: &Torrents,
        guard: BaseGuard,
        _: NoArgs,
    ) -> Result<TorrentsDto, ToolError> {
        let caller = guard.subject().caller.clone();
        let list = torrents
            .torrents
            .process(ListTorrents { guard })
            .await
            .map_err(tool_error)?;
        torrents.listed(caller, list.agent, list.torrents).await
    }
}

/// `add`: as the gRPC handler does, a URL on a known source needs
/// `torrents.add`, any other one `torrents.add_arbitrary`.
struct Add;

impl Operation<Torrents> for Add {
    const NAME: &'static str = "add";
    const DESCRIPTION: &'static str = "Add a torrent from a `.torrent` URL or a magnet link.";
    const EFFECT: Effect = Effect::Create;
    type Args = AddTorrentArgs;
    type Output = Added;
    type Scope = OnOrganization;
    type Rule = AddKnownRule;

    async fn run(
        torrents: &Torrents,
        known: AddKnownGuard,
        args: AddTorrentArgs,
    ) -> Result<Added, ToolError> {
        let url = Url::parse(args.url.trim()).map_err(|_| ToolError::new("invalid input"))?;
        let options = AddOptions {
            category: args.category.unwrap_or_default(),
            tags: args.tags.unwrap_or_default(),
            stopped: args.stopped.unwrap_or(false),
            ..AddOptions::default()
        };
        let classified = torrents
            .sources
            .process(Classify { url })
            .await
            .map_err(tool_error)?;
        match classified {
            Classified::Known(url) => {
                torrents
                    .torrents
                    .process(AddKnown {
                        guard: known,
                        url,
                        options,
                    })
                    .await
                    .map_err(tool_error)?;
            }
            Classified::Arbitrary(url) => {
                let caller = known.subject().caller.clone();
                let arbitrary =
                    guard::<_, AddArbitraryRule>(&torrents.resolver, caller, Organization).await?;
                torrents
                    .torrents
                    .process(AddArbitrary {
                        guard: arbitrary,
                        source: TorrentSource::Url(url.into()),
                        options,
                    })
                    .await
                    .map_err(tool_error)?;
            }
        }
        Ok(Added { added: true })
    }
}

/// `start`: start torrents.
struct Start;

impl Operation<Torrents> for Start {
    const NAME: &'static str = "start";
    const DESCRIPTION: &'static str = "Start torrents.";
    const EFFECT: Effect = Effect::Update;
    type Args = HashesArgs;
    type Output = Done;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        torrents: &Torrents,
        guard: ManageGuard,
        args: HashesArgs,
    ) -> Result<Done, ToolError> {
        torrents
            .manage(guard, &args.hashes, ManageKind::Start)
            .await
    }
}

/// `stop`: stop torrents.
struct Stop;

impl Operation<Torrents> for Stop {
    const NAME: &'static str = "stop";
    const DESCRIPTION: &'static str = "Stop torrents.";
    const EFFECT: Effect = Effect::Update;
    type Args = HashesArgs;
    type Output = Done;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        torrents: &Torrents,
        guard: ManageGuard,
        args: HashesArgs,
    ) -> Result<Done, ToolError> {
        torrents.manage(guard, &args.hashes, ManageKind::Stop).await
    }
}

/// `remove`: remove torrents, and maybe their files.
struct Remove;

impl Operation<Torrents> for Remove {
    const NAME: &'static str = "remove";
    const DESCRIPTION: &'static str = "Remove torrents, and their files if `delete_files` is true.";
    const EFFECT: Effect = Effect::Destroy;
    type Args = RemoveTorrentsArgs;
    type Output = Done;
    type Scope = OnOrganization;
    type Rule = Manage;

    async fn run(
        torrents: &Torrents,
        guard: ManageGuard,
        args: RemoveTorrentsArgs,
    ) -> Result<Done, ToolError> {
        let kind = ManageKind::Delete {
            delete_files: args.delete_files.unwrap_or(false),
        };
        torrents.manage(guard, &args.hashes, kind).await
    }
}

/// `files`: the files of one torrent.
struct Files;

impl Operation<Torrents> for Files {
    const NAME: &'static str = "files";
    const DESCRIPTION: &'static str = "The files of one torrent, with the index `copy` takes.";
    const EFFECT: Effect = Effect::Read;
    type Args = InfoHashArgs;
    type Output = TorrentFiles;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        torrents: &Torrents,
        guard: BaseGuard,
        args: InfoHashArgs,
    ) -> Result<TorrentFiles, ToolError> {
        let info_hash =
            InfoHash::parse(&args.info_hash).ok_or_else(|| ToolError::new("invalid input"))?;
        let detail = torrents
            .torrents
            .process(GetDetail { guard, info_hash })
            .await
            .map_err(tool_error)?;
        Ok(TorrentFiles {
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
}

/// `copy`: copy a torrent's files into a DirectoryVFD.
struct Copy;

impl Operation<Torrents> for Copy {
    const NAME: &'static str = "copy";
    const DESCRIPTION: &'static str = "Copy downloaded files of a torrent into the DirectoryVFD \
         `into`, keeping the torrent's folders. Returns at once with where each file will be \
         stored; you are told when the copy ends. The torrent is not changed.";
    const EFFECT: Effect = Effect::Create;
    type Args = CopyArgs;
    type Output = CopyStartedDto;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        torrents: &Torrents,
        guard: BaseGuard,
        args: CopyArgs,
    ) -> Result<CopyStartedDto, ToolError> {
        let info_hash =
            InfoHash::parse(&args.info_hash).ok_or_else(|| ToolError::new("invalid input"))?;
        let started = torrents
            .copies
            .process(CopyFiles {
                guard,
                info_hash,
                indexes: args.files,
                grant: args.into.0,
            })
            .await
            .map_err(tool_error)?;
        Ok(CopyStartedDto {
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
}

/// `copy_status`: how far a copy is.
struct CopyStatusOp;

impl Operation<Torrents> for CopyStatusOp {
    const NAME: &'static str = "copy_status";
    const DESCRIPTION: &'static str = "How far a copy is: its state and the bytes uploaded.";
    const EFFECT: Effect = Effect::Read;
    type Args = CopyIdArgs;
    type Output = CopyStatus;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        torrents: &Torrents,
        guard: BaseGuard,
        args: CopyIdArgs,
    ) -> Result<CopyStatus, ToolError> {
        let id = Uuid::parse_str(&args.copy_id).map_err(|_| ToolError::new("invalid input"))?;
        let copy = torrents
            .copies
            .process(GetCopy { guard, id })
            .await
            .map_err(tool_error)?;
        Ok(CopyStatus {
            state: copy.state.as_str().to_owned(),
            bytes_done: copy.bytes_done,
            bytes_total: copy.bytes_total,
            failure: copy.failure.map(|reason| reason.sentence().to_owned()),
        })
    }
}
