//! The torrents: listing them with their metadata, asking qBittorrent about
//! one, adding and changing them.
//!
//! Veritas never fetches a torrent's URL itself: qBittorrent does.

use crate::entities::db::category::CategoryId;
use crate::entities::db::torrent::Attributes;
use crate::error::Error;
use crate::model::{
    AddOptions, Command, CommandOutcome, InfoHash, LiveTorrent, MAX_TORRENT_FILE_BYTES,
    ManageAction, ManageKind, Peer, QbCategory, TorrentDetail, TorrentSource, TransferInfo,
};
use crate::services::catalog::{CatalogService, ListMetadata, SearchTorrents};
use crate::services::hub::{AgentHub, AgentStatus, Dispatch, Holds, Snapshot, unexpected};
use crate::services::site::SiteSource;
use crate::services::source::KnownUrl;
use crate::services::{AddArbitraryGuard, AddKnownGuard, BaseGuard, ManageGuard};
use kanau::processor::Processor;
use std::collections::HashMap;
use std::sync::Arc;
use url::Url;

/// The longest URL or magnet link accepted, in bytes.
const MAX_URL_BYTES: usize = 4096;

/// Lists, adds and changes torrents through the agent.
#[derive(Clone)]
pub struct TorrentService {
    hub: AgentHub,
    catalog: CatalogService,
}

impl TorrentService {
    pub const fn new(hub: AgentHub, catalog: CatalogService) -> Self {
        Self { hub, catalog }
    }

    /// Every torrent with its metadata, newest first. Unguarded: each
    /// operation calling it is guarded.
    async fn list(&self) -> Result<TorrentList, Error> {
        let snapshot = self.hub.process(Snapshot).await?;
        let mut metadata: HashMap<InfoHash, _> = self
            .catalog
            .process(ListMetadata)
            .await?
            .into_iter()
            .map(|row| (row.info_hash.clone(), row))
            .collect();
        let mut torrents: Vec<TorrentItem> = snapshot
            .torrents
            .into_iter()
            .map(|torrent| match metadata.remove(&torrent.info_hash) {
                Some(row) => TorrentItem {
                    torrent,
                    title: row.title,
                    category_id: row.category_id,
                    attributes: row.attributes.0,
                },
                None => TorrentItem {
                    torrent,
                    title: None,
                    category_id: None,
                    attributes: Attributes::new(),
                },
            })
            .collect();
        torrents.sort_unstable_by(|a, b| {
            (b.torrent.added_at.cmp(&a.torrent.added_at))
                .then_with(|| a.torrent.info_hash.cmp(&b.torrent.info_hash))
        });
        Ok(TorrentList {
            agent: snapshot.agent,
            torrents,
            transfer: snapshot.transfer,
            qb_categories: snapshot.qb_categories,
            qb_tags: snapshot.qb_tags,
        })
    }

    /// `NotFound` unless qBittorrent has the torrent, as last reported.
    async fn require(&self, info_hash: &InfoHash) -> Result<(), Error> {
        let info_hash = info_hash.clone();
        if self.hub.process(Holds { info_hash }).await? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }

    async fn add(&self, source: TorrentSource, options: AddOptions) -> Result<(), Error> {
        if options.tags.iter().any(|tag| !is_tag(tag)) {
            return Err(base::Error::InvalidInput.into());
        }
        let command = Command::Add { source, options };
        self.hub.process(Dispatch { command }).await?;
        Ok(())
    }
}

/// qBittorrent takes tags as a comma-separated list.
fn is_tag(tag: &str) -> bool {
    !tag.trim().is_empty() && !tag.contains(',')
}

/// Every torrent with its metadata, and the state of the agent.
pub struct ListTorrents {
    pub guard: BaseGuard,
}

/// A torrent of qBittorrent with what members recorded about it.
#[derive(Debug, Clone)]
pub struct TorrentItem {
    pub torrent: Arc<LiveTorrent>,
    pub title: Option<String>,
    pub category_id: Option<CategoryId>,
    pub attributes: Attributes,
}

/// The torrents as last reported, newest first: the last known state while
/// the agent is away.
#[derive(Debug, Clone)]
pub struct TorrentList {
    pub agent: AgentStatus,
    pub torrents: Vec<TorrentItem>,
    pub transfer: TransferInfo,
    pub qb_categories: Vec<QbCategory>,
    pub qb_tags: Vec<String>,
}

impl Processor<ListTorrents> for TorrentService {
    type Output = TorrentList;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListTorrents", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListTorrents) -> Result<TorrentList, Error> {
        self.list().await
    }
}

/// The torrents a fuzzy search over names, titles, category names and
/// attributes matches, best match first, at most `limit`, with their
/// metadata. A blank `query` is `InvalidInput`.
pub struct FindTorrents {
    pub guard: BaseGuard,
    pub query: String,
    pub limit: usize,
}

/// What [`FindTorrents`] found, and the state of the agent.
#[derive(Debug, Clone)]
pub struct FoundTorrents {
    pub agent: AgentStatus,
    pub torrents: Vec<TorrentItem>,
}

impl Processor<FindTorrents> for TorrentService {
    type Output = FoundTorrents;
    type Error = Error;

    #[tracing::instrument(name = "Service:FindTorrents", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: FindTorrents) -> Result<FoundTorrents, Error> {
        let hits = self
            .catalog
            .process(SearchTorrents {
                guard: input.guard,
                query: input.query,
                category: None,
            })
            .await?;
        let list = self.list().await?;
        Ok(FoundTorrents {
            agent: list.agent,
            torrents: in_order(
                list.torrents,
                |item| &item.torrent.info_hash,
                &hits,
                input.limit,
            ),
        })
    }
}

/// The items `hits` names, in its order, at most `limit`. A hit no item has
/// is left out: the search index lags behind qBittorrent.
fn in_order<T>(
    items: Vec<T>,
    key: impl Fn(&T) -> &InfoHash,
    hits: &[InfoHash],
    limit: usize,
) -> Vec<T> {
    let mut by_hash: HashMap<InfoHash, T> = items
        .into_iter()
        .map(|item| (key(&item).clone(), item))
        .collect();
    hits.iter()
        .filter_map(|hash| by_hash.remove(hash))
        .take(limit)
        .collect()
}

/// Properties, trackers and files of a torrent, asked of qBittorrent now.
pub struct GetDetail {
    pub guard: BaseGuard,
    pub info_hash: InfoHash,
}

impl Processor<GetDetail> for TorrentService {
    type Output = TorrentDetail;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetDetail", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetDetail) -> Result<TorrentDetail, Error> {
        self.require(&input.info_hash).await?;
        let command = Command::GetDetail(input.info_hash);
        match self.hub.process(Dispatch { command }).await? {
            CommandOutcome::Detail(detail) => Ok(detail),
            outcome => Err(unexpected(&outcome)),
        }
    }
}

/// The connected peers of a torrent, asked of qBittorrent now.
pub struct GetPeers {
    pub guard: BaseGuard,
    pub info_hash: InfoHash,
}

impl Processor<GetPeers> for TorrentService {
    type Output = Vec<Peer>;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetPeers", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetPeers) -> Result<Vec<Peer>, Error> {
        self.require(&input.info_hash).await?;
        let command = Command::GetPeers(input.info_hash);
        match self.hub.process(Dispatch { command }).await? {
            CommandOutcome::Peers(peers) => Ok(peers),
            outcome => Err(unexpected(&outcome)),
        }
    }
}

/// Add the torrent at a URL on a known source.
pub struct AddKnown {
    pub guard: AddKnownGuard,
    pub url: KnownUrl,
    pub options: AddOptions,
}

impl Processor<AddKnown> for TorrentService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:AddKnown", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: AddKnown) -> Result<(), Error> {
        let url = String::from(Url::from(input.url));
        if url.len() > MAX_URL_BYTES {
            return Err(base::Error::InvalidInput.into());
        }
        self.add(TorrentSource::Url(url), input.options).await
    }
}

/// Add a torrent a configured private site handed over, under the rule of
/// [`AddKnown`].
pub struct AddFromSite {
    pub guard: AddKnownGuard,
    pub source: SiteSource,
    pub options: AddOptions,
}

impl Processor<AddFromSite> for TorrentService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:AddFromSite", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: AddFromSite) -> Result<(), Error> {
        let source = input.source.into_source();
        if matches!(&source, TorrentSource::Url(url) if url.len() > MAX_URL_BYTES) {
            return Err(base::Error::InvalidInput.into());
        }
        self.add(source, input.options).await
    }
}

/// Add a torrent from any http(s) URL, magnet link or `.torrent` file.
pub struct AddArbitrary {
    pub guard: AddArbitraryGuard,
    pub source: TorrentSource,
    pub options: AddOptions,
}

impl Processor<AddArbitrary> for TorrentService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:AddArbitrary", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: AddArbitrary) -> Result<(), Error> {
        let valid = match &input.source {
            TorrentSource::Url(url) => {
                url.len() <= MAX_URL_BYTES
                    && Url::parse(url)
                        .is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "magnet"))
            }
            TorrentSource::File { data, .. } => {
                !data.is_empty() && data.len() <= MAX_TORRENT_FILE_BYTES
            }
        };
        if !valid {
            return Err(base::Error::InvalidInput.into());
        }
        self.add(input.source, input.options).await
    }
}

/// Change torrents, or qBittorrent itself.
pub struct Manage {
    pub guard: ManageGuard,
    pub action: ManageAction,
}

/// Whether the action names as many torrents as its kind takes, and its
/// kind's own values are usable.
fn is_valid(action: &ManageAction) -> bool {
    let named = |name: &String| !name.trim().is_empty();
    let torrents = action.hashes.len();
    match &action.kind {
        ManageKind::Rename(name) => torrents == 1 && named(name),
        ManageKind::SetFilePriority { indexes, .. } => torrents == 1 && !indexes.is_empty(),
        ManageKind::SetAltSpeed(_) => torrents == 0,
        ManageKind::CreateCategory(category) => torrents == 0 && named(&category.name),
        ManageKind::RemoveCategory(name) => torrents == 0 && named(name),
        ManageKind::SetLocation(path) => torrents > 0 && named(path),
        ManageKind::AddTags(tags) | ManageKind::RemoveTags(tags) => {
            torrents > 0 && !tags.is_empty() && tags.iter().all(|tag| is_tag(tag))
        }
        ManageKind::SetLimits {
            download_limit,
            upload_limit,
        } => torrents > 0 && *download_limit >= 0 && *upload_limit >= 0,
        ManageKind::Start
        | ManageKind::Stop
        | ManageKind::ForceStart(_)
        | ManageKind::Recheck
        | ManageKind::Reannounce
        | ManageKind::Delete { .. }
        | ManageKind::SetCategory(_)
        | ManageKind::MoveInQueue(_) => torrents > 0,
    }
}

impl Processor<Manage> for TorrentService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Manage", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Manage) -> Result<(), Error> {
        if !is_valid(&input.action) {
            return Err(base::Error::InvalidInput.into());
        }
        let command = Command::Manage(input.action);
        self.hub.process(Dispatch { command }).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(torrents: usize, kind: ManageKind) -> ManageAction {
        let hash = InfoHash::parse(&"a".repeat(40)).unwrap();
        ManageAction {
            hashes: vec![hash; torrents],
            kind,
        }
    }

    #[test]
    fn an_action_names_as_many_torrents_as_its_kind_takes() {
        let rename = || ManageKind::Rename("name".to_owned());
        assert!(is_valid(&action(1, rename())));
        assert!(!is_valid(&action(0, rename())));
        assert!(!is_valid(&action(2, rename())));

        assert!(is_valid(&action(0, ManageKind::SetAltSpeed(true))));
        assert!(!is_valid(&action(1, ManageKind::SetAltSpeed(true))));

        assert!(is_valid(&action(2, ManageKind::Stop)));
        assert!(!is_valid(&action(0, ManageKind::Stop)));
    }

    #[test]
    fn an_action_with_unusable_values_is_refused() {
        let tags =
            |tags: &[&str]| ManageKind::AddTags(tags.iter().map(|t| (*t).to_owned()).collect());
        assert!(!is_valid(&action(1, ManageKind::Rename(" ".to_owned()))));
        assert!(!is_valid(&action(
            1,
            ManageKind::SetLocation(String::new())
        )));
        assert!(!is_valid(&action(
            0,
            ManageKind::RemoveCategory(String::new())
        )));
        assert!(is_valid(&action(1, tags(&["a", "b c"]))));
        assert!(!is_valid(&action(1, tags(&["a,b"]))));
        assert!(!is_valid(&action(1, tags(&[]))));
        // An empty category clears it.
        assert!(is_valid(&action(1, ManageKind::SetCategory(String::new()))));
        let limits = ManageKind::SetLimits {
            download_limit: -1,
            upload_limit: 0,
        };
        assert!(!is_valid(&action(1, limits)));
    }

    #[test]
    fn found_torrents_follow_the_hits() {
        let hash = |c: char| InfoHash::parse(&c.to_string().repeat(40)).unwrap();
        let items = vec![hash('a'), hash('b'), hash('c')];
        // `d` is in the index but no longer in qBittorrent.
        let hits = [hash('c'), hash('d'), hash('a'), hash('b')];
        assert_eq!(
            in_order(items.clone(), |item| item, &hits, 10),
            [hash('c'), hash('a'), hash('b')]
        );
        assert_eq!(
            in_order(items, |item| item, &hits, 2),
            [hash('c'), hash('a')]
        );
    }
}
