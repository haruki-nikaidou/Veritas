//! The catalog: the row of every torrent the agent has reported, the
//! metadata members give it, and the search index projected from both.
//!
//! The index is synced by an explicit [`CatalogService::reindex`] after each
//! write, not by a hook on the write queries: renaming or deleting a
//! category changes documents its query cannot name beforehand.

use crate::entities::db::category::CategoryId;
use crate::entities::db::torrent::{
    Attributes, DeleteTorrents, ListTorrentMetadata, TorrentEntity, UpdateTorrentMetadata,
    UpsertTorrents,
};
use crate::entities::search::{TorrentField, TorrentIndex, TorrentIndexer, TorrentProjection};
use crate::error::Error;
use crate::model::InfoHash;
use crate::services::BaseGuard;
use crate::services::hub::CatalogChange;
use kanau::processor::Processor;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::meilisearch::filter::Filter;
use wakuwaku::entity::meilisearch::search::{Search, SearchRequest};
use wakuwaku::entity::meilisearch::sync::{Indexer, Reindex};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The most info-hashes a search returns.
pub const MAX_SEARCH_HITS: usize = 1000;

const MAX_TITLE_CHARS: usize = 512;
const MAX_ATTRIBUTES: usize = 64;
const MAX_ATTRIBUTE_KEY_CHARS: usize = 64;
const MAX_ATTRIBUTE_VALUE_CHARS: usize = 1024;

/// Torrent rows, their metadata and their search documents.
#[derive(Clone)]
pub struct CatalogService {
    db: Db<PgSource, ReadWrite>,
    meili: Db<MeiliSource, ReadWrite>,
    indexer: TorrentIndexer,
}

impl CatalogService {
    pub fn new(db: Db<PgSource, ReadWrite>, meili: Db<MeiliSource, ReadWrite>) -> Self {
        // Inline with requests: enqueue the writes, don't wait for them.
        let indexer = Indexer::new(db.clone(), meili.clone(), TorrentProjection).without_waiting();
        Self { db, meili, indexer }
    }

    /// Bring the search documents of `keys` in line with their rows. The
    /// index is a projection: a failure is logged and never fails the
    /// operation that changed PostgreSQL.
    #[tracing::instrument(name = "Service:CatalogService.reindex", skip_all, fields(torrents = keys.len()))]
    pub(crate) async fn reindex(&self, keys: Vec<InfoHash>) {
        if let Err(error) = self
            .indexer
            .process(Reindex::<TorrentIndex>::new(keys))
            .await
        {
            tracing::warn!(
                %error,
                "search index not updated; `manage-tool search rebuild` repairs it"
            );
        }
    }
}

/// What members record about a torrent, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    title: Option<String>,
    category_id: Option<CategoryId>,
    attributes: Attributes,
}

impl Metadata {
    /// The title trimmed (empty: none) and at most 512 characters; at most
    /// 64 attributes, their names trimmed and 1 to 64 characters, their
    /// values at most 1024 characters. `InvalidInput` otherwise.
    pub fn parse(
        title: &str,
        category_id: Option<CategoryId>,
        attributes: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, Error> {
        let title = title.trim();
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let mut checked = Attributes::new();
        for (key, value) in attributes {
            let key = key.trim();
            let key_chars = key.chars().count();
            if key_chars == 0
                || key_chars > MAX_ATTRIBUTE_KEY_CHARS
                || value.chars().count() > MAX_ATTRIBUTE_VALUE_CHARS
                // Two names that trim to the same one.
                || checked.insert(key.to_owned(), value).is_some()
                || checked.len() > MAX_ATTRIBUTES
            {
                return Err(base::Error::InvalidInput.into());
            }
        }
        Ok(Self {
            title: (!title.is_empty()).then(|| title.to_owned()),
            category_id,
            attributes: checked,
        })
    }
}

/// Record what an update of the agent means for the catalog. Unguarded:
/// only the agent link calls it.
#[derive(Debug, Clone)]
pub struct SyncCatalog {
    pub change: CatalogChange,
}

impl Processor<SyncCatalog> for CatalogService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:SyncCatalog", skip_all, err)]
    async fn process(&self, input: SyncCatalog) -> Result<(), Error> {
        let CatalogChange { seen, removed } = input.change;
        if !seen.is_empty() {
            let changed = self.db.process(UpsertTorrents { rows: seen }).await?;
            self.reindex(changed).await;
        }
        if !removed.is_empty() {
            self.db
                .process(DeleteTorrents {
                    hashes: removed.clone(),
                })
                .await?;
            // The indexer deletes the documents whose rows are gone.
            self.reindex(removed).await;
        }
        Ok(())
    }
}

/// Replace the metadata of a torrent. `NotFound` for a torrent never
/// reported, or a category that does not exist.
pub struct UpdateMetadata {
    pub guard: BaseGuard,
    pub info_hash: InfoHash,
    pub metadata: Metadata,
}

impl Processor<UpdateMetadata> for CatalogService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateMetadata", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateMetadata) -> Result<(), Error> {
        let Metadata {
            title,
            category_id,
            attributes,
        } = input.metadata;
        let updated = self
            .db
            .process(UpdateTorrentMetadata {
                info_hash: input.info_hash.clone(),
                title,
                category_id,
                attributes,
            })
            .await;
        match updated {
            Ok(true) => {}
            Ok(false) => return Err(base::Error::NotFound.into()),
            // The category is gone.
            Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
                return Err(base::Error::NotFound.into());
            }
            Err(error) => return Err(error.into()),
        }
        self.reindex(vec![input.info_hash]).await;
        Ok(())
    }
}

/// Full-text search over names, titles, category names and attributes,
/// within `category` when given. Outputs the info-hashes, best match first,
/// at most [`MAX_SEARCH_HITS`]. A blank `query` is `InvalidInput`.
pub struct SearchTorrents {
    pub guard: BaseGuard,
    pub query: String,
    pub category: Option<CategoryId>,
}

impl Processor<SearchTorrents> for CatalogService {
    type Output = Vec<InfoHash>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SearchTorrents", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SearchTorrents) -> Result<Vec<InfoHash>, Error> {
        let query = input.query.trim();
        if query.is_empty() {
            return Err(base::Error::InvalidInput.into());
        }
        let request = SearchRequest::<TorrentIndex> {
            q: Some(query.to_owned()),
            filter: input.category.map(|category| {
                Filter::Eq(TorrentField::CategoryId, category.0.to_string().into())
            }),
            hits_per_page: Some(MAX_SEARCH_HITS),
            ..SearchRequest::new()
        };
        let results = self
            .meili
            .process(Search::unscoped(request).max_hits_per_page(MAX_SEARCH_HITS))
            .await?;
        Ok(results
            .hits
            .into_iter()
            .map(|hit| hit.result.info_hash)
            .collect())
    }
}

/// The rows that carry metadata. Unguarded: [`TorrentService`] joins them
/// to the live torrents under its own guard.
///
/// [`TorrentService`]: crate::services::torrent::TorrentService
#[derive(Debug, Clone, Copy)]
pub(crate) struct ListMetadata;

impl Processor<ListMetadata> for CatalogService {
    type Output = Vec<TorrentEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListMetadata", skip_all, err)]
    async fn process(&self, _: ListMetadata) -> Result<Vec<TorrentEntity>, Error> {
        Ok(self.db.process(ListTorrentMetadata).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributes(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn metadata_is_trimmed() {
        let metadata =
            Metadata::parse("  A title ", None, attributes(&[(" year ", "2024")])).unwrap();
        assert_eq!(metadata.title.as_deref(), Some("A title"));
        assert_eq!(
            metadata.attributes.get("year").map(String::as_str),
            Some("2024")
        );
        assert_eq!(Metadata::parse("  ", None, []).unwrap().title, None);
    }

    #[test]
    fn metadata_out_of_bounds_is_refused() {
        let long_title = "t".repeat(513);
        let long_key = "k".repeat(65);
        let long_value = "v".repeat(1025);
        let too_many: Vec<_> = (0..65).map(|n| (n.to_string(), String::new())).collect();
        assert!(Metadata::parse(&long_title, None, []).is_err());
        assert!(Metadata::parse("", None, attributes(&[(" ", "x")])).is_err());
        assert!(Metadata::parse("", None, attributes(&[(&long_key, "x")])).is_err());
        assert!(Metadata::parse("", None, attributes(&[("k", &long_value)])).is_err());
        assert!(Metadata::parse("", None, attributes(&[("k", "1"), ("k ", "2")])).is_err());
        assert!(Metadata::parse("", None, too_many).is_err());
    }
}
