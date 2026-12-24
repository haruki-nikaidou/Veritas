//! The environment of the stream tests: PostgreSQL (`DATABASE_URL`; each
//! test gets a fresh database), Redis (`REDIS_URL`, default
//! `redis://127.0.0.1:6379`) and Iggy (`IGGY_URL`, default
//! `iggy://iggy:iggy@127.0.0.1:8090`, stream `IGGY_STREAM`, default `airi`,
//! with the `service_storage_work` topic provisioned). Both buckets are in
//! memory; the platform's signer answers `https://signed.test/<path>`.

#![allow(dead_code, clippy::unwrap_used)]

use base::entities::redis::RedisDb;
use base::events::Publisher;
use base::services::config::{ConfigLoader, ConfigUpdater};
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::entities::db::role::RoleId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::signer::Signer;
use rebac::{AuthMethod, Caller, Organization, Subject};
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::scope::Scope;
use service_storage::services::bucket::Bucket;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, IssueGrant};
use service_storage::services::quota::QuotaService;
use service_storage::services::storage::{PutObject, Storage};
use service_storage::services::transfer::TransferService;
use service_storage::utils::key::ObjectKey;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use stream::entities::db::episode::EpisodeId;
use stream::entities::db::title::TitleId;
use stream::services::bucket::PlatformBucket;
use stream::services::library::{CreateEpisode, CreateTitle, LibraryService};
use stream::services::playback::PlaybackService;
use stream::services::submission::SubmissionService;
use stream::services::{AgentGuard, AgentRule, Base, BaseGuard, Manage, ManageGuard, utc};
use uuid::Uuid;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

pub struct Media;

impl Scope for Media {
    const NAME: &'static str = "test_media";
}

/// Signs nothing: a URL naming the path.
#[derive(Debug)]
pub struct TestSigner;

#[async_trait::async_trait]
impl Signer for TestSigner {
    async fn signed_url(
        &self,
        _method: http::Method,
        path: &Path,
        _expires_in: Duration,
    ) -> object_store::Result<url::Url> {
        Ok(url::Url::parse(&format!("https://signed.test/{path}")).unwrap())
    }
}

pub fn pg(pool: &PgPool) -> Db<PgSource, ReadWrite> {
    Db::new(PgSource::new(pool.clone()))
}

pub fn pg_read(pool: &PgPool) -> Db<PgSource, ReadOnly> {
    Db::new(PgSource::new(pool.clone()))
}

fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into())
}

pub async fn redis() -> RedisDb<ReadWrite> {
    redis_at(redis_url()).await
}

/// Redis's database 1, which the other tests do not touch.
pub async fn redis_apart() -> RedisDb<ReadWrite> {
    redis_at(format!("{}/1", redis_url().trim_end_matches('/'))).await
}

async fn redis_at(url: String) -> RedisDb<ReadWrite> {
    let connection = redis::Client::open(url)
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
    Db::new(RedisSource::new(connection))
}

pub async fn publisher() -> Publisher {
    let iggy = IggyClient::from_connection_string(
        &std::env::var("IGGY_URL").unwrap_or_else(|_| "iggy://iggy:iggy@127.0.0.1:8090".into()),
    )
    .unwrap();
    iggy.connect().await.unwrap();
    Publisher::new(
        Arc::new(iggy),
        &std::env::var("IGGY_STREAM").unwrap_or_else(|_| "airi".into()),
    )
    .unwrap()
}

/// An active member named `name` with 1000 bytes of storage, holding root
/// when `root`.
pub async fn member(pool: &PgPool, name: &str, root: bool) -> MemberId {
    let id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "membership"."subject" ("id", "kind") VALUES ($1, 'member')"#)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO "membership"."member" ("id", "state", "username", "display_name")
           VALUES ($1, 'active', $2, $2)"#,
    )
    .bind(id)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
    if root {
        sqlx::query(
            r#"INSERT INTO "membership"."organization_role_grant"
               ("id", "role_id", "role_kind", "subject_id", "subject_kind")
               VALUES ($1, $2, 'root', $3, 'member')"#,
        )
        .bind(Uuid::now_v7())
        .bind(RoleId::ROOT.0)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    }
    pg(pool)
        .process(UpsertMemberQuota {
            member: MemberId(id),
            limit_bytes: 1000,
            at: utc(SystemTime::now()),
        })
        .await
        .unwrap();
    MemberId(id)
}

pub struct Env {
    pub pool: PgPool,
    /// The platform bucket.
    pub platform: Arc<InMemory>,
    pub grants: GrantService,
    pub media: Storage<Media>,
    pub library: LibraryService,
    pub submissions: SubmissionService,
    pub playback: PlaybackService,
    pub redis: RedisDb<ReadWrite>,
    pub resolver: PermissionResolver,
    /// Holds root.
    pub member: MemberId,
}

pub async fn env(pool: PgPool) -> Env {
    env_on(pool, redis().await).await
}

pub async fn env_on(pool: PgPool, redis: RedisDb<ReadWrite>) -> Env {
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let platform = Arc::new(InMemory::new());
    let platform_bucket = PlatformBucket::fixed(platform.clone(), Arc::new(TestSigner));
    let quota = QuotaService::new(
        pg(&pool),
        ConfigLoader::new(pg_read(&pool), redis.clone()),
        ConfigUpdater::new(pg(&pool), redis.clone()),
        MembershipQueryService::new(pg_read(&pool)),
    );
    let grants = GrantService::new(redis.clone(), publisher().await);
    let transfers = TransferService::new(pg(&pool), bucket.clone(), quota.clone());
    let submissions = SubmissionService::new(
        pg(&pool),
        redis.clone(),
        platform_bucket.clone(),
        grants.clone(),
        transfers.clone(),
    );
    let library = LibraryService::new(
        pg(&pool),
        platform_bucket.clone(),
        grants.clone(),
        transfers,
    );
    let playback = PlaybackService::new(pg(&pool), platform_bucket);
    let media = Storage::new(pg(&pool), bucket, quota);
    let resolver = PermissionResolver::new(pg_read(&pool), redis.clone());
    let member = member(&pool, "root", true).await;
    Env {
        pool,
        platform,
        grants,
        media,
        library,
        submissions,
        playback,
        redis,
        resolver,
        member,
    }
}

pub fn key(text: &str) -> ObjectKey {
    ObjectKey::parse(text).unwrap()
}

impl Env {
    fn caller(&self, member: MemberId) -> Caller {
        #[allow(clippy::disallowed_methods)]
        Caller::new(
            Subject::Member(member.0),
            Uuid::now_v7(),
            SystemTime::now(),
            vec![AuthMethod::Password],
        )
    }

    pub async fn manage(&self) -> ManageGuard {
        base::rpc::guard::<_, Manage>(&self.resolver, self.caller(self.member), Organization)
            .await
            .unwrap()
    }

    pub async fn watch(&self) -> BaseGuard {
        base::rpc::guard::<_, Base>(&self.resolver, self.caller(self.member), Organization)
            .await
            .unwrap()
    }

    pub async fn agent(&self) -> AgentGuard {
        base::rpc::guard::<_, AgentRule>(&self.resolver, self.caller(self.member), Organization)
            .await
            .unwrap()
    }

    /// Store `body` as `name` in `member`'s media storage and grant reading
    /// it.
    pub async fn granted(&self, member: MemberId, name: &str, body: &'static [u8]) -> Grant {
        self.media
            .process(PutObject {
                member,
                key: key(name),
                body: Bytes::from_static(body),
            })
            .await
            .unwrap();
        let token = self
            .grants
            .process(IssueGrant::<Media>::file(
                member,
                &key(name),
                GrantAccess::Read,
                "test:label".into(),
            ))
            .await
            .unwrap();
        Grant::Token(token)
    }

    /// A new title holding episode 1.
    pub async fn episode(&self, name: &str) -> (TitleId, EpisodeId) {
        let title = self
            .library
            .process(CreateTitle {
                guard: self.manage().await,
                name: name.into(),
            })
            .await
            .unwrap();
        let episode = self
            .library
            .process(CreateEpisode {
                guard: self.manage().await,
                title: title.id,
                number: 1,
                name: String::new(),
            })
            .await
            .unwrap();
        (title.id, episode.episode.id)
    }

    /// Whether the platform bucket holds `path`.
    pub async fn holds(&self, path: &str) -> bool {
        use object_store::ObjectStoreExt;
        self.platform.head(&Path::from(path)).await.is_ok()
    }

    /// Put `body` at `path` of the platform bucket.
    pub async fn put_platform(&self, path: &str, body: &'static [u8]) {
        use object_store::ObjectStoreExt;
        self.platform
            .put(&Path::from(path), Bytes::from_static(body).into())
            .await
            .unwrap();
    }
}
