//! The Meilisearch index `torrent_torrents`: a projection of
//! `torrent.torrent` (with each row's category name) for full-text search.
//!
//! PostgreSQL is the source of truth. The services reindex the rows they
//! change through [`TorrentIndexer`]; `manage-tool search provision` applies
//! the settings ([`provision`]) and `manage-tool search rebuild` refills the
//! index from the table ([`rebuild`]), which repairs anything a failed
//! reindex left behind.

use crate::entities::db::torrent::{
    Attributes, LoadTorrentDocuments, PageTorrentDocuments, TorrentDocumentRow,
};
use crate::model::InfoHash;
use kanau::processor::Processor;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use wakuwaku::deps::meilisearch_sdk::errors::Error as MeiliError;
use wakuwaku::deps::meilisearch_sdk::settings::Settings;
use wakuwaku::entity::meilisearch::filter::Field;
use wakuwaku::entity::meilisearch::sync::{
    self, Indexer, Projection, RebuildOptions, Rebuilt, Scan, SyncError,
};
use wakuwaku::entity::meilisearch::write::{ApplySettings, WaitTask};
use wakuwaku::entity::meilisearch::{MeiliSource, NoField, SearchIndex};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, Entity, ReadWrite};

/// How long [`provision`] waits for Meilisearch to apply the settings.
const PROVISION_TIMEOUT: Duration = Duration::from_secs(30);

/// What a search may match and return for one torrent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TorrentDocument {
    pub info_hash: InfoHash,
    /// The torrent's name in qBittorrent.
    pub name: String,
    pub title: Option<String>,
    pub category_id: Option<String>,
    /// The category's name.
    pub category: Option<String>,
    pub attributes: Attributes,
}

/// The attributes a search of [`TorrentIndex`] may filter on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TorrentField {
    CategoryId,
}

impl Field for TorrentField {
    const ALL: &'static [Self] = &[Self::CategoryId];

    fn name(self) -> &'static str {
        match self {
            Self::CategoryId => "category_id",
        }
    }
}

/// The index `torrent_torrents`.
#[derive(Debug, Clone, Copy)]
pub struct TorrentIndex;

impl Entity for TorrentIndex {}

impl SearchIndex for TorrentIndex {
    const UID: &'static str = "torrent_torrents";
    const PRIMARY_KEY: &'static str = "info_hash";
    type Key = InfoHash;
    type Document = TorrentDocument;
    type Filterable = TorrentField;
    type Sortable = NoField;

    fn settings() -> Settings {
        Settings::new()
            // In order of weight: a match in the title ranks first.
            .with_searchable_attributes(["title", "name", "category", "attributes"])
            .with_displayed_attributes([
                "info_hash",
                "name",
                "title",
                "category_id",
                "category",
                "attributes",
            ])
    }
}

/// Every row of `torrent.torrent` is a document.
#[derive(Debug, Clone, Copy)]
pub struct TorrentProjection;

impl Projection for TorrentProjection {
    type Index = TorrentIndex;
    type Row = TorrentDocumentRow;
    type Load = LoadTorrentDocuments;

    fn load(&self, keys: &[InfoHash]) -> LoadTorrentDocuments {
        LoadTorrentDocuments {
            hashes: keys.to_vec(),
        }
    }

    fn key(&self, row: &TorrentDocumentRow) -> InfoHash {
        row.info_hash.clone()
    }

    fn project(&self, row: TorrentDocumentRow) -> Option<TorrentDocument> {
        Some(TorrentDocument {
            info_hash: row.info_hash,
            name: row.name,
            title: row.title,
            category_id: row.category_id.map(|id| id.0.to_string()),
            category: row.category,
            attributes: row.attributes.0,
        })
    }
}

impl Scan for TorrentProjection {
    type Page = PageTorrentDocuments;

    fn page(&self, after: Option<&InfoHash>, limit: usize) -> PageTorrentDocuments {
        PageTorrentDocuments {
            after: after.cloned(),
            limit: i64::try_from(limit).unwrap_or(i64::MAX),
        }
    }
}

/// Reindexes torrents by info-hash. It loads from the primary: a lagging
/// replica would hand it the row as it was before the write.
pub type TorrentIndexer =
    Indexer<Db<PgSource, ReadWrite>, Db<MeiliSource, ReadWrite>, TorrentProjection>;

/// Create the index if it is missing and apply its settings.
pub async fn provision(meili: &Db<MeiliSource, ReadWrite>) -> Result<(), MeiliError> {
    let task = meili.process(ApplySettings::<TorrentIndex>::new()).await?;
    meili.process(WaitTask::new(task, PROVISION_TIMEOUT)).await
}

/// Refill the index from every row of `torrent.torrent` and swap it in.
pub async fn rebuild(
    pg: &Db<PgSource, ReadWrite>,
    meili: &Db<MeiliSource, ReadWrite>,
) -> Result<Rebuilt, SyncError<sqlx::Error>> {
    sync::rebuild(&TorrentProjection, pg, meili, &RebuildOptions::default()).await
}
