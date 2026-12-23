//! `TransferService` against an in-memory bucket: uploads a program makes
//! itself, located objects and copies.

mod common;

use bytes::Bytes;
use common::{member, pg, quota};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::{ObjectStore, ObjectStoreExt};
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::error::Error;
use service_storage::hooks::stale_uploads::ReleaseStaleUploads;
use service_storage::scope::Scope;
use service_storage::services::bucket::Bucket;
use service_storage::services::quota::Allowance;
use service_storage::services::storage::{GetObject, PutObject, Storage};
use service_storage::services::transfer::{
    ConfirmUpload, CopyObject, LocateObjects, Location, OpenObject, READ_PART_BYTES, RenewUploads,
    ReserveUpload, SendObject, TransferService,
};
use service_storage::utils::key::ObjectKey;
use service_storage::utils::time::utc;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::SystemTime;
use tokio_stream::StreamExt;
use wakuwaku::CronTick;

struct Media;

impl Scope for Media {
    const NAME: &'static str = "test_media";
}

struct Notes;

impl Scope for Notes {
    const NAME: &'static str = "test_notes";
}

fn key(text: &str) -> ObjectKey {
    ObjectKey::parse(text).unwrap()
}

fn directory(member: MemberId, base: &str) -> Location {
    Location {
        member,
        scope: Media::NAME.to_owned(),
        base: base.to_owned(),
        directory: true,
    }
}

async fn transfers(pool: &PgPool, bucket: &Bucket) -> TransferService {
    TransferService::new(pg(pool), bucket.clone(), quota(pool).await)
}

async fn limit(pool: &PgPool, member: MemberId, limit_bytes: i64) {
    pg(pool)
        .process(UpsertMemberQuota {
            member,
            limit_bytes,
            at: utc(SystemTime::now().into()),
        })
        .await
        .unwrap();
}

async fn used(pool: &PgPool, member: MemberId) -> u64 {
    quota(pool)
        .await
        .process(Allowance { member })
        .await
        .unwrap()
        .used_bytes
}

async fn keys(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(r#"SELECT "key" FROM "service_storage"."object" ORDER BY "key""#)
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn paths(store: &dyn ObjectStore) -> Vec<String> {
    let mut paths: Vec<String> = store
        .list(None)
        .map(|meta| meta.unwrap().location.to_string())
        .collect()
        .await;
    paths.sort();
    paths
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reserved_upload_is_confirmed_once_it_is_in_the_bucket(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let transfers = transfers(&pool, &bucket).await;
    let location = directory(alice, "out/");

    let reservation = transfers
        .process(ReserveUpload {
            location: location.clone(),
            rel: "a.mkv".into(),
            size_bytes: 5,
        })
        .await
        .unwrap();
    assert_eq!(reservation.key.as_str(), "out/a.mkv");
    assert_eq!(
        reservation.bucket_path,
        format!("{}/test_media/out/a.mkv", alice.0)
    );
    store
        .put(
            &Path::from(reservation.bucket_path.as_str()),
            Bytes::from_static(b"hello").into(),
        )
        .await
        .unwrap();

    let stored = transfers
        .process(ConfirmUpload {
            location: location.clone(),
            rel: "a.mkv".into(),
        })
        .await
        .unwrap();
    assert_eq!(stored.size_bytes, 5);
    assert_eq!(used(&pool, alice).await, 5);
    let body = Storage::<Media>::new(pg(&pool), bucket, quota(&pool).await)
        .process(GetObject {
            member: alice,
            key: key("out/a.mkv"),
        })
        .await
        .unwrap();
    assert_eq!(body.as_deref(), Some(&b"hello"[..]));
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_upload_of_another_size_is_released(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let transfers = transfers(&pool, &bucket).await;
    let location = directory(alice, "out/");

    let reservation = transfers
        .process(ReserveUpload {
            location: location.clone(),
            rel: "a.mkv".into(),
            size_bytes: 5,
        })
        .await
        .unwrap();
    store
        .put(
            &Path::from(reservation.bucket_path.as_str()),
            Bytes::from_static(b"abc").into(),
        )
        .await
        .unwrap();

    let confirmed = transfers
        .process(ConfirmUpload {
            location,
            rel: "a.mkv".into(),
        })
        .await;
    assert!(matches!(confirmed, Err(Error::Backend(_))), "{confirmed:?}");
    assert!(keys(&pool).await.is_empty());
    assert_eq!(used(&pool, alice).await, 0);
    assert!(paths(store.as_ref()).await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_renewed_reservation_outlives_the_stale_job(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let transfers = transfers(&pool, &bucket).await;
    for rel in ["a.mkv", "b.mkv"] {
        transfers
            .process(ReserveUpload {
                location: directory(alice, "out/"),
                rel: rel.into(),
                size_bytes: 5,
            })
            .await
            .unwrap();
    }
    // A reservation under a sibling prefix that sorts right after `out/`.
    transfers
        .process(ReserveUpload {
            location: directory(alice, "out-2/"),
            rel: "c.mkv".into(),
            size_bytes: 5,
        })
        .await
        .unwrap();
    sqlx::query(
        r#"UPDATE "service_storage"."object" SET "created_at" = "created_at" - interval '2 hours'"#,
    )
    .execute(&pool)
    .await
    .unwrap();

    let renewed = transfers
        .process(RenewUploads {
            location: directory(alice, "out/"),
        })
        .await
        .unwrap();
    assert_eq!(renewed, 2);
    ReleaseStaleUploads::new(pg(&pool), bucket)
        .process(CronTick {
            run: 0,
            fired_at: SystemTime::now(),
        })
        .await
        .unwrap();

    assert_eq!(keys(&pool).await, ["out/a.mkv", "out/b.mkv"]);
    assert_eq!(used(&pool, alice).await, 10);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_directory_is_located_with_relative_paths(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let media = Storage::<Media>::new(pg(&pool), bucket.clone(), quota(&pool).await);
    for name in [
        "disc/BDMV/index.bdmv",
        "disc/BDMV/STREAM/00002.m2ts",
        "other/x",
    ] {
        media
            .process(PutObject {
                member: alice,
                key: key(name),
                body: Bytes::from_static(b"xy"),
            })
            .await
            .unwrap();
    }
    let transfers = transfers(&pool, &bucket).await;

    let located = transfers
        .process(LocateObjects {
            location: directory(alice, "disc/"),
        })
        .await
        .unwrap();
    let rels: Vec<&str> = located.iter().map(|object| object.rel.as_str()).collect();
    assert_eq!(rels, ["BDMV/STREAM/00002.m2ts", "BDMV/index.bdmv"]);
    assert_eq!(located[1].size_bytes, 2);
    assert_eq!(
        located[1].bucket_path,
        format!("{}/test_media/disc/BDMV/index.bdmv", alice.0)
    );

    let file = transfers
        .process(LocateObjects {
            location: Location {
                member: alice,
                scope: Media::NAME.to_owned(),
                base: "other/x".into(),
                directory: false,
            },
        })
        .await
        .unwrap();
    assert_eq!(file.len(), 1);
    assert_eq!(file[0].rel, "x");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_object_is_read_whole_in_parts(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 64 * 1024 * 1024).await;
    let media = Storage::<Media>::new(pg(&pool), bucket.clone(), quota(&pool).await);
    let transfers = transfers(&pool, &bucket).await;
    let part = usize::try_from(READ_PART_BYTES).unwrap();

    for (name, size) in [
        ("empty", 0),
        ("one", part),
        ("over", part + 1),
        ("three", 2 * part + 3),
    ] {
        let body: Vec<u8> = (0..=250_u8).cycle().take(size).collect();
        media
            .process(PutObject {
                member: alice,
                key: key(name),
                body: Bytes::from(body.clone()),
            })
            .await
            .unwrap();
        let mut reader = transfers
            .process(OpenObject {
                member: alice,
                scope: Media::NAME,
                key: key(name),
            })
            .await
            .unwrap();
        let mut read = Vec::new();
        while let Some(bytes) = reader.next().await.unwrap() {
            assert!(bytes.len() <= part, "{name}");
            read.extend_from_slice(&bytes);
        }
        assert!(read == body, "{name}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_object_replaced_while_it_is_read_fails(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 64 * 1024 * 1024).await;
    let size = usize::try_from(READ_PART_BYTES).unwrap() + 1;
    Storage::<Media>::new(pg(&pool), bucket.clone(), quota(&pool).await)
        .process(PutObject {
            member: alice,
            key: key("film.mkv"),
            body: Bytes::from(vec![1_u8; size]),
        })
        .await
        .unwrap();
    let mut reader = transfers(&pool, &bucket)
        .await
        .process(OpenObject {
            member: alice,
            scope: Media::NAME,
            key: key("film.mkv"),
        })
        .await
        .unwrap();
    assert!(reader.next().await.unwrap().is_some());

    let path = Path::from(format!("{}/test_media/film.mkv", alice.0));
    store
        .put(&path, Bytes::from(vec![2_u8; size]).into())
        .await
        .unwrap();
    let next = reader.next().await;
    assert!(matches!(next, Err(Error::Backend(_))), "{next:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_copy_replaces_its_destination_and_charges_once(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let media = Storage::<Media>::new(pg(&pool), bucket.clone(), quota(&pool).await);
    let notes = Storage::<Notes>::new(pg(&pool), bucket.clone(), quota(&pool).await);
    media
        .process(PutObject {
            member: alice,
            key: key("film.mkv"),
            body: Bytes::from_static(b"film!"),
        })
        .await
        .unwrap();
    notes
        .process(PutObject {
            member: alice,
            key: key("kept.mkv"),
            body: Bytes::from_static(b"old"),
        })
        .await
        .unwrap();
    assert_eq!(used(&pool, alice).await, 8);
    let transfers = transfers(&pool, &bucket).await;

    let copied = transfers
        .process(CopyObject {
            member: alice,
            from_scope: Media::NAME,
            from: key("film.mkv"),
            to_scope: Notes::NAME,
            to: key("kept.mkv"),
        })
        .await
        .unwrap();
    assert_eq!(copied.size_bytes, 5);
    assert_eq!(used(&pool, alice).await, 10);
    let body = notes
        .process(GetObject {
            member: alice,
            key: key("kept.mkv"),
        })
        .await
        .unwrap();
    assert_eq!(body.as_deref(), Some(&b"film!"[..]));

    let missing = transfers
        .process(CopyObject {
            member: alice,
            from_scope: Media::NAME,
            from: key("missing"),
            to_scope: Notes::NAME,
            to: key("other"),
        })
        .await;
    assert!(
        matches!(missing, Err(Error::Internal(base::Error::NotFound))),
        "{missing:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_stored_file_is_sent_to_another_bucket(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let media = Storage::<Media>::new(pg(&pool), bucket.clone(), quota(&pool).await);
    media
        .process(PutObject {
            member: alice,
            key: key("film.mkv"),
            body: Bytes::from_static(b"film!"),
        })
        .await
        .unwrap();
    let transfers = transfers(&pool, &bucket).await;
    let other = Arc::new(InMemory::new());
    let file = |base: &str| Location {
        member: alice,
        scope: Media::NAME.to_owned(),
        base: base.to_owned(),
        directory: false,
    };

    let sent = transfers
        .process(SendObject {
            location: file("film.mkv"),
            to: other.clone(),
            path: Path::from("incoming/film"),
            moved: Arc::new(|_| {}),
        })
        .await
        .unwrap();
    assert_eq!(sent, 5);
    let stored = other
        .get(&Path::from("incoming/film"))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(stored.as_ref(), b"film!");

    let missing = transfers
        .process(SendObject {
            location: file("missing.mkv"),
            to: other,
            path: Path::from("incoming/missing"),
            moved: Arc::new(|_| {}),
        })
        .await;
    assert!(
        matches!(missing, Err(Error::Internal(base::Error::NotFound))),
        "{missing:?}"
    );
}
