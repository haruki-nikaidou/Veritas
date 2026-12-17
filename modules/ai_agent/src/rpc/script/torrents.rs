//! `torrents`: the torrent manager's torrents.

use super::dto::{
    AddTorrentArgs, Added, Done, HashesArgs, RemoveTorrentsArgs, Torrent, Torrents as TorrentsDto,
};
use super::{arg, host_error, json, method, method_with, no_such_method, torrent_error};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;
use torrent::model::{AddOptions, InfoHash, ManageAction, ManageKind, TorrentSource};
use torrent::services::source::{Classified, Classify, SourceService};
use torrent::services::torrent::{
    AddArbitrary, AddKnown, ListTorrents, Manage as ManageTorrents, TorrentService,
};
use torrent::services::{AddArbitraryRule, AddKnownRule, Base, Manage};
use url::Url;

pub(super) struct Torrents {
    pub(super) torrents: TorrentService,
    pub(super) sources: SourceService,
    pub(super) resolver: PermissionResolver,
    pub(super) caller: Caller,
}

/// The info-hashes `hashes`; `invalid input` for a malformed one.
fn info_hashes(hashes: &[String]) -> Result<Vec<InfoHash>, HostError> {
    hashes
        .iter()
        .map(|hash| InfoHash::parse(hash).ok_or_else(|| HostError::new("invalid input")))
        .collect()
}

impl Torrents {
    async fn list(&self) -> Result<Value, HostError> {
        let guard = guard::<_, Base>(&self.resolver, self.caller.clone(), Organization)
            .await
            .map_err(host_error)?;
        let list = self
            .torrents
            .process(ListTorrents { guard })
            .await
            .map_err(torrent_error)?;
        json(TorrentsDto {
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

    /// Add as `torrent`'s gRPC handler does: a URL on a known source needs
    /// `torrents.add`, any other one `torrents.add_arbitrary`.
    async fn add(&self, args: AddTorrentArgs) -> Result<Value, HostError> {
        let url = Url::parse(args.url.trim()).map_err(|_| HostError::new("invalid input"))?;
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
            .map_err(torrent_error)?;
        match classified {
            Classified::Known(url) => {
                let guard =
                    guard::<_, AddKnownRule>(&self.resolver, self.caller.clone(), Organization)
                        .await
                        .map_err(host_error)?;
                self.torrents
                    .process(AddKnown {
                        guard,
                        url,
                        options,
                    })
                    .await
                    .map_err(torrent_error)?;
            }
            Classified::Arbitrary(url) => {
                let guard =
                    guard::<_, AddArbitraryRule>(&self.resolver, self.caller.clone(), Organization)
                        .await
                        .map_err(host_error)?;
                self.torrents
                    .process(AddArbitrary {
                        guard,
                        source: TorrentSource::Url(url.into()),
                        options,
                    })
                    .await
                    .map_err(torrent_error)?;
            }
        }
        json(Added { added: true })
    }

    async fn manage(&self, hashes: &[String], kind: ManageKind) -> Result<Value, HostError> {
        let action = ManageAction {
            hashes: info_hashes(hashes)?,
            kind,
        };
        let guard = guard::<_, Manage>(&self.resolver, self.caller.clone(), Organization)
            .await
            .map_err(host_error)?;
        self.torrents
            .process(ManageTorrents { guard, action })
            .await
            .map_err(torrent_error)?;
        json(Done { ok: true })
    }
}

impl HostObject for Torrents {
    fn name(&self) -> &'static str {
        "torrents"
    }

    fn description(&self) -> &'static str {
        "The torrents of the torrent manager's qBittorrent."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method(
                "list",
                "Every torrent, newest first, and whether the torrent agent is connected.",
            ),
            method_with::<AddTorrentArgs>(
                "add",
                "Add a torrent from a `.torrent` URL or a magnet link.",
            ),
            method_with::<HashesArgs>("start", "Start torrents."),
            method_with::<HashesArgs>("stop", "Stop torrents."),
            method_with::<RemoveTorrentsArgs>(
                "remove",
                "Remove torrents, and their files if `delete_files` is true.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "list" => self.list().await,
                "add" => self.add(arg(&args)?).await,
                "start" => {
                    let args: HashesArgs = arg(&args)?;
                    self.manage(&args.hashes, ManageKind::Start).await
                }
                "stop" => {
                    let args: HashesArgs = arg(&args)?;
                    self.manage(&args.hashes, ManageKind::Stop).await
                }
                "remove" => {
                    let args: RemoveTorrentsArgs = arg(&args)?;
                    let kind = ManageKind::Delete {
                        delete_files: args.delete_files.unwrap_or(false),
                    };
                    self.manage(&args.hashes, kind).await
                }
                _ => Err(no_such_method()),
            }
        })
    }
}
