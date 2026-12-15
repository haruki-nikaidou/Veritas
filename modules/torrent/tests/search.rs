//! The search index follows the table: a torrent is found by its title once
//! reindexed, and no longer once its row is gone.
//!
//! Needs PostgreSQL (`DATABASE_URL`; the test gets a fresh database) and
//! Meilisearch (`MEILISEARCH_URL`, default `http://127.0.0.1:7700`, with
//! `MEILISEARCH_API_KEY`). The index is the real one, shared by every run:
//! the test only touches a torrent and a word of its own.

#![cfg(feature = "server")]

use kanau::processor::Processor;
use sqlx::PgPool;
use std::collections::BTreeMap;
use torrent::entities::db::torrent::{DeleteTorrents, UpdateTorrentMetadata, UpsertTorrents};
use torrent::entities::search::{TorrentIndex, TorrentProjection, provision};
use torrent::model::InfoHash;
use uuid::Uuid;
use wakuwaku::deps::meilisearch_sdk::client::Client;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::meilisearch::search::{Search, SearchRequest};
use wakuwaku::entity::meilisearch::sync::{Indexer, Reindex};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

fn meilisearch() -> Db<MeiliSource, ReadWrite> {
    let url = std::env::var("MEILISEARCH_URL").unwrap_or_else(|_| "http://127.0.0.1:7700".into());
    let key = std::env::var("MEILISEARCH_API_KEY").ok();
    Db::new(MeiliSource::new(Client::new(url, key).unwrap()))
}

async fn found(meili: &Db<MeiliSource, ReadWrite>, word: &str) -> Vec<InfoHash> {
    let request = SearchRequest::<TorrentIndex> {
        q: Some(word.to_owned()),
        ..SearchRequest::new()
    };
    let results = meili.process(Search::unscoped(request)).await.unwrap();
    results
        .hits
        .into_iter()
        .map(|hit| hit.result.info_hash)
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_torrent_is_found_by_its_title_until_it_is_deleted(pool: PgPool) {
    let db: Db<PgSource, ReadWrite> = Db::new(PgSource::new(pool));
    let meili = meilisearch();
    provision(&meili).await.unwrap();
    // Waits for Meilisearch to apply each write.
    let indexer = Indexer::new(db.clone(), meili.clone(), TorrentProjection);

    // 32 hex digits of a UUID, padded to 40.
    let hash = InfoHash::parse(&format!("00000000{}", Uuid::now_v7().simple())).unwrap();
    let word = format!("w{}", Uuid::now_v7().simple());
    db.process(UpsertTorrents {
        rows: vec![(hash.clone(), "ubuntu.iso".to_owned())],
    })
    .await
    .unwrap();
    db.process(UpdateTorrentMetadata {
        info_hash: hash.clone(),
        title: Some(format!("The {word} release")),
        category_id: None,
        attributes: BTreeMap::new(),
    })
    .await
    .unwrap();
    let reindex = || Reindex::<TorrentIndex>::new(vec![hash.clone()]);

    indexer.process(reindex()).await.unwrap();
    assert_eq!(found(&meili, &word).await, std::slice::from_ref(&hash));

    db.process(DeleteTorrents {
        hashes: vec![hash.clone()],
    })
    .await
    .unwrap();
    indexer.process(reindex()).await.unwrap();
    assert!(found(&meili, &word).await.is_empty());
}
