//! The memory queries: a record replaced by its key, and the keyword and
//! vector searches.

mod common;

use common::{member, pg};
use home_agent::entities::db::memory::{
    FindMemory, MemoryEntity, MemoryKind, SearchByVector, SearchByWords, SetMemoryEmbedding,
    UpsertMemory,
};
use home_agent::utils::like::word_patterns;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use sqlx::PgPool;
use time::PrimitiveDateTime;
use time::macros::datetime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

async fn save(
    db: &Db<PgSource, ReadWrite>,
    member: MemberId,
    key: &str,
    content: &str,
    at: PrimitiveDateTime,
) -> MemoryEntity {
    db.process(UpsertMemory {
        id: Uuid::now_v7(),
        member,
        kind: MemoryKind::Fact,
        key: key.into(),
        content: content.into(),
        pinned: false,
        at,
    })
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn saving_a_key_again_replaces_it_and_drops_its_embedding(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let first = save(
        &db,
        alice,
        "nas",
        "The NAS is a DS920+.",
        datetime!(2026-12-20 10:00),
    )
    .await;
    db.process(SetMemoryEmbedding {
        id: first.id,
        vector: "[1,0]".into(),
        reference: "p/m/0".into(),
    })
    .await
    .unwrap();
    let embedded = db
        .process(FindMemory {
            member: alice,
            kind: MemoryKind::Fact,
            key: "nas".into(),
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(embedded.embedding_ref.as_deref(), Some("p/m/0"));

    let second = save(
        &db,
        alice,
        "nas",
        "The NAS is a DS1522+.",
        datetime!(2026-12-20 11:00),
    )
    .await;
    assert_eq!(second.id, first.id);
    assert_eq!(second.content, "The NAS is a DS1522+.");
    assert_eq!(second.embedding_ref, None);
    assert_eq!(second.created_at, first.created_at);
}

#[sqlx::test(migrations = "../../migrations")]
async fn more_matching_words_rank_higher_and_wildcards_are_literal(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    let at = datetime!(2026-12-20 10:00);
    save(&db, alice, "router", "The router is in the attic.", at).await;
    save(
        &db,
        alice,
        "router-ip",
        "The router answers at 10.0.0.1.",
        at,
    )
    .await;
    save(&db, alice, "discount", "The plan is 50% off.", at).await;
    save(&db, alice, "count", "There are 500 films.", at).await;
    save(&db, bob, "router", "Bob's router is in the attic.", at).await;

    let found = |query: &str| SearchByWords {
        member: alice,
        words: word_patterns(query),
        kind: None,
        limit: 10,
    };
    let keys = |rows: Vec<MemoryEntity>| rows.into_iter().map(|row| row.key).collect::<Vec<_>>();

    let ranked = keys(db.process(found("router attic")).await.unwrap());
    assert_eq!(ranked, ["router", "router-ip"]);
    let percent = keys(db.process(found("50%")).await.unwrap());
    assert_eq!(percent, ["discount"]);
    assert!(db.process(found("garage")).await.unwrap().is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_vector_search_finds_the_nearest_of_the_same_model(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let at = datetime!(2026-12-20 10:00);
    for (key, vector, reference) in [
        ("east", "[1,0,0]", "p/m/3"),
        ("north", "[0,1,0]", "p/m/3"),
        ("up", "[0,0,1]", "p/m/3"),
        ("other-model", "[1,0,0]", "p/other/3"),
    ] {
        let row = save(&db, alice, key, key, at).await;
        db.process(SetMemoryEmbedding {
            id: row.id,
            vector: vector.into(),
            reference: reference.into(),
        })
        .await
        .unwrap();
    }
    let rows = db
        .process(SearchByVector {
            member: alice,
            reference: "p/m/3".into(),
            vector: "[0.9,0.1,0]".into(),
            kind: None,
            limit: 10,
        })
        .await
        .unwrap();
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys[0], "east");
    assert_eq!(keys.len(), 3);
    assert!(!keys.contains(&"other-model"));
}
