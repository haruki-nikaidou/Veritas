//! `torrents`: the torrents of the torrent manager.

use super::dto::{
    AddTorrentArgs, Added, Done, HashesArgs, RemoveTorrentsArgs, Torrent, Torrents as TorrentsDto,
};
use crate::error::Error;
use crate::model::{AddOptions, InfoHash, ManageAction, ManageKind, TorrentSource};
use crate::services::source::{Classified, Classify, SourceService};
use crate::services::torrent::{
    AddArbitrary, AddKnown, ListTorrents, Manage as ManageTorrents, TorrentService,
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

const LIST: &str = "list";
const ADD: &str = "add";
const START: &str = "start";
const STOP: &str = "stop";
const REMOVE: &str = "remove";

pub struct Torrents {
    torrents: TorrentService,
    sources: SourceService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
}

/// What a model is told about `error`: its own words, but for an internal
/// one.
fn tool_error(error: Error) -> ToolError {
    match error {
        Error::Internal(error) => error.into(),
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
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            torrents,
            sources,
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
            ],
        }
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

    /// Every rule includes [`Base`]. `add` is listed for a caller who may
    /// add from a known source: whether a URL is one is known only once it
    /// is given.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            if !permits::<_, Base>(&self.resolver, caller, Organization).await? {
                return Ok(Vec::new());
            }
            let mut ops = vec![LIST];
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
