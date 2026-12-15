//! The catalog's non-simple SQL: the upsert of reported torrents, and the
//! two queries search documents are built from.
//!
//! Needs PostgreSQL (`DATABASE_URL`; each test gets a fresh database).

#![cfg(feature = "server")]

use kanau::processor::Processor;
use sqlx::PgPool;
use std::collections::BTreeMap;
use torrent::entities::db::category::{CategoryId, InsertCategory};
use torrent::entities::db::torrent::{
    ListTorrentMetadata, LoadTorrentDocuments, PageTorrentDocuments, UpdateTorrentMetadata,
    UpsertTorrents,
};
use torrent::model::InfoHash;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

fn db(pool: &PgPool) -> Db<PgSource, ReadWrite> {
    Db::new(PgSource::new(pool.clone()))
}

fn hash(digit: char) -> InfoHash {
    InfoHash::parse(&digit.to_string().repeat(40)).unwrap()
}

async fn upsert(db: &Db<PgSource, ReadWrite>, rows: &[(char, &str)]) -> Vec<InfoHash> {
    let rows = rows
        .iter()
        .map(|(digit, name)| (hash(*digit), (*name).to_owned()))
        .collect();
    let mut changed = db.process(UpsertTorrents { rows }).await.unwrap();
    changed.sort();
    changed
}

/// A category named `name`, with the torrent `digit` filed under it.
async fn file_under(db: &Db<PgSource, ReadWrite>, digit: char, name: &str) -> CategoryId {
    let id = CategoryId::generate();
    let name = name.to_owned();
    db.process(InsertCategory { id, name }).await.unwrap();
    let updated = db
        .process(UpdateTorrentMetadata {
            info_hash: hash(digit),
            title: Some("A title".to_owned()),
            category_id: Some(id),
            attributes: BTreeMap::from([("year".to_owned(), "2024".to_owned())]),
        })
        .await
        .unwrap();
    assert!(updated);
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn upsert_reports_new_and_renamed_torrents_and_keeps_metadata(pool: PgPool) {
    let db = db(&pool);
    assert_eq!(
        upsert(&db, &[('a', "alpha"), ('b', "beta")]).await,
        [hash('a'), hash('b')]
    );
    let category = file_under(&db, 'a', "Films").await;

    // `a` is unchanged, `b` renamed, `c` new.
    assert_eq!(
        upsert(&db, &[('a', "alpha"), ('b', "gamma"), ('c', "delta")]).await,
        [hash('b'), hash('c')]
    );
    // Renaming `a` leaves what members gave it.
    assert_eq!(upsert(&db, &[('a', "omega")]).await, [hash('a')]);

    let with_metadata = db.process(ListTorrentMetadata).await.unwrap();
    assert_eq!(with_metadata.len(), 1);
    let row = &with_metadata[0];
    assert_eq!(row.info_hash, hash('a'));
    assert_eq!(row.name, "omega");
    assert_eq!(row.title.as_deref(), Some("A title"));
    assert_eq!(row.category_id, Some(category));
    assert_eq!(
        row.attributes.0.get("year").map(String::as_str),
        Some("2024")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn documents_carry_the_name_of_their_category(pool: PgPool) {
    let db = db(&pool);
    upsert(&db, &[('a', "alpha"), ('b', "beta")]).await;
    let category = file_under(&db, 'a', "Films").await;

    let mut rows = db
        .process(LoadTorrentDocuments {
            hashes: vec![hash('b'), hash('a'), hash('f')],
        })
        .await
        .unwrap();
    rows.sort_by(|a, b| a.info_hash.cmp(&b.info_hash));
    // `f` has no row.
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].category_id, Some(category));
    assert_eq!(rows[0].category.as_deref(), Some("Films"));
    assert_eq!(rows[1].category_id, None);
    assert_eq!(rows[1].category, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn pages_follow_the_info_hash_and_stop_at_the_limit(pool: PgPool) {
    let db = db(&pool);
    upsert(&db, &[('c', "gamma"), ('a', "alpha"), ('b', "beta")]).await;
    file_under(&db, 'b', "Films").await;

    let page = async |after: Option<char>| -> Vec<InfoHash> {
        db.process(PageTorrentDocuments {
            after: after.map(hash),
            limit: 2,
        })
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.info_hash)
        .collect()
    };
    assert_eq!(page(None).await, [hash('a'), hash('b')]);
    assert_eq!(page(Some('b')).await, [hash('c')]);
    assert!(page(Some('c')).await.is_empty());
}
