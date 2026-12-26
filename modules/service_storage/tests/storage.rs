//! `Storage<S>` and the hooks against an in-memory bucket.

mod common;

use bytes::Bytes;
use common::{member, pg, quota};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::events::member::MemberPurged;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::{
    CopyOptions, GetOptions, GetResult, ListResult, MultipartUpload, ObjectMeta, ObjectStore,
    PutMultipartOptions, PutOptions, PutPayload, PutResult,
};
use service_storage::entities::db::object::ReserveObject;
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::error::Error;
use service_storage::hooks::purge::PurgeMemberObjects;
use service_storage::hooks::stale_uploads::ReleaseStaleUploads;
use service_storage::scope::Scope;
use service_storage::services::bucket::Bucket;
use service_storage::services::quota::Allowance;
use service_storage::services::storage::{
    ChildView, DeleteObject, DeleteObjects, GetObject, ListChildren, MAX_LIST, PutObject,
    StatObject, Storage,
};
use service_storage::utils::key::ObjectKey;
use service_storage::utils::time::utc;
use sqlx::PgPool;
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio_stream::{Stream, StreamExt};
use wakuwaku::iggy::EventHandler;
use wakuwaku::{CronTick, ServiceCreation};

struct Notes;

impl Scope for Notes {
    const NAME: &'static str = "test_notes";
}

struct Media;

impl Scope for Media {
    const NAME: &'static str = "test_media";
}

fn key(text: &str) -> ObjectKey {
    ObjectKey::parse(text).unwrap()
}

async fn storage<S: Scope>(pool: &PgPool, bucket: &Bucket) -> Storage<S> {
    Storage::new(pg(pool), bucket.clone(), quota(pool).await)
}

/// Give `member` a limit of its own.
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

/// Every path in `store`, sorted.
async fn paths(store: &dyn ObjectStore) -> Vec<String> {
    let mut paths: Vec<String> = store
        .list(None)
        .map(|meta| meta.unwrap().location.to_string())
        .collect()
        .await;
    paths.sort();
    paths
}

async fn object_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar(r#"SELECT count(*) FROM "service_storage"."object""#)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_put_object_is_read_back(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let notes = storage::<Notes>(&pool, &bucket).await;

    let view = notes
        .process(PutObject {
            member: alice,
            key: key("a/b.txt"),
            body: Bytes::from_static(b"hello"),
        })
        .await
        .unwrap();
    assert_eq!(view.size_bytes, 5);

    let body = notes
        .process(GetObject {
            member: alice,
            key: key("a/b.txt"),
        })
        .await
        .unwrap();
    assert_eq!(body.as_deref(), Some(&b"hello"[..]));
    let stat = notes
        .process(StatObject {
            member: alice,
            key: key("a/b.txt"),
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stat.size_bytes, 5);
    assert_eq!(used(&pool, alice).await, 5);
    assert_eq!(
        paths(store.as_ref()).await,
        [format!("{}/test_notes/a/b.txt", alice.0)]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_limit_covers_every_scope(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 10).await;
    let body = Bytes::from_static(b"123456");

    storage::<Notes>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("a"),
            body: body.clone(),
        })
        .await
        .unwrap();
    let over = storage::<Media>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("a"),
            body,
        })
        .await;
    assert!(matches!(over, Err(Error::QuotaExceeded)), "{over:?}");
    assert_eq!(paths(store.as_ref()).await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_default_limit_applies_without_an_own_one(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;

    let over = storage::<Notes>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("a"),
            body: Bytes::from_static(b"1"),
        })
        .await;
    assert!(matches!(over, Err(Error::QuotaExceeded)), "{over:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_key_is_written_once(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let notes = storage::<Notes>(&pool, &bucket).await;
    let put = |body: &'static [u8]| PutObject {
        member: alice,
        key: key("a"),
        body: Bytes::from_static(body),
    };

    notes.process(put(b"first")).await.unwrap();
    let again = notes.process(put(b"second")).await;
    assert!(matches!(again, Err(Error::KeyTaken)), "{again:?}");
    let body = notes
        .process(GetObject {
            member: alice,
            key: key("a"),
        })
        .await
        .unwrap();
    assert_eq!(body.as_deref(), Some(&b"first"[..]));
    assert_eq!(used(&pool, alice).await, 5);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_scope_cannot_read_another(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    storage::<Notes>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("a"),
            body: Bytes::from_static(b"notes"),
        })
        .await
        .unwrap();

    let body = storage::<Media>(&pool, &bucket)
        .await
        .process(GetObject {
            member: alice,
            key: key("a"),
        })
        .await
        .unwrap();
    assert_eq!(body, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn children_are_what_a_directory_holds_directly(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let notes = storage::<Notes>(&pool, &bucket).await;
    for name in [
        "d/B", "d/a", "d/a-x", "d/a/1", "d/a/2/3", "d/a0", "d2/x", "top",
    ] {
        notes
            .process(PutObject {
                member: alice,
                key: key(name),
                body: Bytes::from_static(b"12"),
            })
            .await
            .unwrap();
    }
    storage::<Media>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("d/other-scope"),
            body: Bytes::from_static(b"1"),
        })
        .await
        .unwrap();
    // An upload in flight is not there yet.
    let reserved = pg(&pool)
        .process(ReserveObject {
            member: alice,
            scope: Notes::NAME.to_owned(),
            key: "d/uploading".to_owned(),
            size_bytes: 1,
            limit_bytes: 1000,
            at: utc(SystemTime::now().into()),
        })
        .await
        .unwrap();
    assert!(reserved);

    let list = |prefix: &str, after: Option<&str>, limit| {
        notes.process(ListChildren {
            member: alice,
            prefix: prefix.to_owned(),
            after: after.map(str::to_owned),
            limit,
        })
    };
    // Each as (name, the size of the object there, whether a directory).
    let seen = |children: Vec<ChildView>| -> Vec<(String, Option<u64>, bool)> {
        children
            .into_iter()
            .map(|child| {
                let size = child.object.map(|object| object.size_bytes);
                (child.name, size, child.directory)
            })
            .collect()
    };
    let child = |name: &str, size, directory| (name.to_owned(), size, directory);

    // By name as bytes, whatever the database sorts text by: `B` before
    // `a`, though the keys under `a/` sort after `a-x`. `a` is both.
    assert_eq!(
        seen(list("d/", None, 10).await.unwrap()),
        [
            child("B", Some(2), false),
            child("a", Some(2), true),
            child("a-x", Some(2), false),
            child("a0", Some(2), false),
        ]
    );
    assert_eq!(
        seen(list("d/", Some("a"), 1).await.unwrap()),
        [child("a-x", Some(2), false)]
    );
    assert_eq!(
        seen(list("d/a/", None, 10).await.unwrap()),
        [child("1", Some(2), false), child("2", None, true)]
    );
    assert_eq!(
        seen(list("", None, 10).await.unwrap()),
        [
            child("d", None, true),
            child("d2", None, true),
            child("top", Some(2), false),
        ]
    );
    assert_eq!(list("none/", None, 10).await.unwrap(), []);
    assert!(matches!(
        list("d", None, 10).await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_delete_frees_the_bytes(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;
    let notes = storage::<Notes>(&pool, &bucket).await;
    notes
        .process(PutObject {
            member: alice,
            key: key("a"),
            body: Bytes::from_static(b"hello"),
        })
        .await
        .unwrap();
    let delete = || DeleteObject {
        member: alice,
        key: key("a"),
    };

    assert!(notes.process(delete()).await.unwrap());
    let body = notes
        .process(GetObject {
            member: alice,
            key: key("a"),
        })
        .await
        .unwrap();
    assert_eq!(body, None);
    assert_eq!(used(&pool, alice).await, 0);
    assert!(paths(store.as_ref()).await.is_empty());
    assert!(!notes.process(delete()).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_prefix_is_deleted_with_its_bytes_given_back(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 10_000).await;
    let notes = storage::<Notes>(&pool, &bucket).await;
    let put = |key: String| PutObject {
        member: alice,
        key: ObjectKey::parse(key).unwrap(),
        body: Bytes::from_static(b"12"),
    };
    // More under the prefix than one round lists.
    for n in 0..=MAX_LIST {
        notes.process(put(format!("d/{n:04}"))).await.unwrap();
    }
    for kept in ["d2/a", "top"] {
        notes.process(put(kept.to_owned())).await.unwrap();
    }
    storage::<Media>(&pool, &bucket)
        .await
        .process(put("d/a".to_owned()))
        .await
        .unwrap();
    let delete = |prefix: &str| DeleteObjects {
        member: alice,
        prefix: prefix.to_owned(),
    };

    assert!(notes.process(delete("d/")).await.unwrap());
    // Keys that only start alike, and another scope's, stay.
    assert_eq!(
        paths(store.as_ref()).await,
        [
            format!("{}/test_media/d/a", alice.0),
            format!("{}/test_notes/d2/a", alice.0),
            format!("{}/test_notes/top", alice.0),
        ]
    );
    assert_eq!(object_rows(&pool).await, 3);
    assert_eq!(used(&pool, alice).await, 6);
    assert!(!notes.process(delete("d/")).await.unwrap());
    assert!(matches!(
        notes.process(delete("a b")).await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
}

/// An in-memory bucket that refuses every upload.
#[derive(Debug, Default)]
struct RefusingStore(InMemory);

impl fmt::Display for RefusingStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RefusingStore")
    }
}

type PathStream = Pin<Box<dyn Stream<Item = object_store::Result<Path>> + Send>>;
type MetaStream = Pin<Box<dyn Stream<Item = object_store::Result<ObjectMeta>> + Send>>;

#[async_trait::async_trait]
impl ObjectStore for RefusingStore {
    async fn put_opts(
        &self,
        _: &Path,
        _: PutPayload,
        _: PutOptions,
    ) -> object_store::Result<PutResult> {
        Err(object_store::Error::Generic {
            store: "RefusingStore",
            source: "uploads are refused".into(),
        })
    }

    async fn put_multipart_opts(
        &self,
        location: &Path,
        options: PutMultipartOptions,
    ) -> object_store::Result<Box<dyn MultipartUpload>> {
        self.0.put_multipart_opts(location, options).await
    }

    async fn get_opts(
        &self,
        location: &Path,
        options: GetOptions,
    ) -> object_store::Result<GetResult> {
        self.0.get_opts(location, options).await
    }

    fn delete_stream(&self, locations: PathStream) -> PathStream {
        self.0.delete_stream(locations)
    }

    fn list(&self, prefix: Option<&Path>) -> MetaStream {
        self.0.list(prefix)
    }

    async fn list_with_delimiter(&self, prefix: Option<&Path>) -> object_store::Result<ListResult> {
        self.0.list_with_delimiter(prefix).await
    }

    async fn copy_opts(
        &self,
        from: &Path,
        to: &Path,
        options: CopyOptions,
    ) -> object_store::Result<()> {
        self.0.copy_opts(from, to, options).await
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_upload_charges_nothing(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(RefusingStore::default()));
    let alice = member(&pool, "alice").await;
    limit(&pool, alice, 1000).await;

    let failed = storage::<Notes>(&pool, &bucket)
        .await
        .process(PutObject {
            member: alice,
            key: key("a"),
            body: Bytes::from_static(b"hello"),
        })
        .await;
    assert!(matches!(failed, Err(Error::Backend(_))), "{failed:?}");
    assert_eq!(used(&pool, alice).await, 0);
    assert_eq!(object_rows(&pool).await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn stale_uploads_are_released(pool: PgPool) {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let alice = member(&pool, "alice").await;
    let now = SystemTime::now();
    let reserve = |key: &str, size_bytes, at: SystemTime| ReserveObject {
        member: alice,
        scope: Notes::NAME.to_owned(),
        key: key.to_owned(),
        size_bytes,
        limit_bytes: 1000,
        at: utc(at.into()),
    };
    let db = pg(&pool);
    assert!(
        db.process(reserve("old", 7, now - Duration::from_secs(2 * 60 * 60)))
            .await
            .unwrap()
    );
    assert!(db.process(reserve("fresh", 3, now)).await.unwrap());

    ReleaseStaleUploads::new(pg(&pool), bucket)
        .process(CronTick {
            run: 0,
            fired_at: SystemTime::now(),
        })
        .await
        .unwrap();

    let keys: Vec<String> = sqlx::query_scalar(r#"SELECT "key" FROM "service_storage"."object""#)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(keys, ["fresh"]);
    assert_eq!(used(&pool, alice).await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_purged_member_loses_its_objects(pool: PgPool) {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    let notes = storage::<Notes>(&pool, &bucket).await;
    for owner in [alice, bob] {
        limit(&pool, owner, 1000).await;
        for name in ["a", "b/c"] {
            notes
                .process(PutObject {
                    member: owner,
                    key: key(name),
                    body: Bytes::from_static(b"x"),
                })
                .await
                .unwrap();
        }
    }

    PurgeMemberObjects::create_service(bucket)
        .handle(&[MemberPurged { member_id: alice.0 }])
        .await
        .unwrap();

    assert_eq!(
        paths(store.as_ref()).await,
        [
            format!("{}/test_notes/a", bob.0),
            format!("{}/test_notes/b/c", bob.0),
        ]
    );
}
