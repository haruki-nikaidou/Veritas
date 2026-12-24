//! Tasks from queue to end, against an in-memory bucket: the claim, the
//! leases, the outputs and the job that requeues a lost runner's tasks.
//!
//! Needs PostgreSQL (`DATABASE_URL`; each test gets a fresh database), Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`) and Iggy (`IGGY_URL`,
//! default `iggy://iggy:iggy@127.0.0.1:8090`, stream `IGGY_STREAM`, default
//! `airi`, with the `service_storage_work` topic provisioned).

#![cfg(feature = "server")]

use ai_background_task::entities::db::task::{ClaimTask, FindTaskById, InsertTask, TaskState};
use ai_background_task::entities::redis::runner::{RUNNER_KEY, RUNNER_SEEN};
use ai_background_task::error::Error;
use ai_background_task::hooks::expired::RequeueExpiredTasks;
use ai_background_task::model::job::{FfprobeJob, InputRef, Job};
use ai_background_task::model::value::{InputName, RelPath};
use ai_background_task::model::{Failure, LEASE, Tool};
use ai_background_task::services::runner::{Claim, Finish, Outcome, Report, ReserveOutputs};
use ai_background_task::services::task::{
    CancelTask, GetTask, QueueTask, RunnerOnline, TaskService,
};
use ai_background_task::services::{RunnerGuard, RunnerRule, utc};
use base::entities::redis::RedisDb;
use base::events::Publisher;
use base::services::config::{ConfigLoader, ConfigUpdater};
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::entities::db::role::RoleId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use object_store::ObjectStoreExt;
use object_store::memory::InMemory;
use object_store::path::Path;
use rebac::{AuthMethod, Caller, Organization, Subject};
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::scope::Scope;
use service_storage::services::bucket::Bucket;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, IssueGrant};
use service_storage::services::quota::QuotaService;
use service_storage::services::storage::{PutObject, StatObject, Storage};
use service_storage::services::transfer::TransferService;
use service_storage::utils::key::ObjectKey;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::SystemTime;
use uuid::Uuid;
use wakuwaku::CronTick;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

struct Media;

impl Scope for Media {
    const NAME: &'static str = "test_media";
}

fn pg(pool: &PgPool) -> Db<PgSource, ReadWrite> {
    Db::new(PgSource::new(pool.clone()))
}

fn pg_read(pool: &PgPool) -> Db<PgSource, ReadOnly> {
    Db::new(PgSource::new(pool.clone()))
}

fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into())
}

async fn redis_at(url: String) -> RedisDb<ReadWrite> {
    let connection = redis::Client::open(url)
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
    Db::new(RedisSource::new(connection))
}

async fn redis() -> RedisDb<ReadWrite> {
    redis_at(redis_url()).await
}

async fn publisher() -> Publisher {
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

/// An active member holding root, with 1000 bytes of storage.
async fn root(pool: &PgPool) -> MemberId {
    let id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "membership"."subject" ("id", "kind") VALUES ($1, 'member')"#)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO "membership"."member" ("id", "state", "username", "display_name")
           VALUES ($1, 'active', 'root', 'root')"#,
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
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

struct Env {
    pool: PgPool,
    store: Arc<InMemory>,
    tasks: TaskService,
    grants: GrantService,
    media: Storage<Media>,
    resolver: PermissionResolver,
    member: MemberId,
}

async fn env(pool: PgPool) -> Env {
    env_on(pool, redis().await).await
}

async fn env_on(pool: PgPool, redis: RedisDb<ReadWrite>) -> Env {
    let store = Arc::new(InMemory::new());
    let bucket = Bucket::fixed(store.clone());
    let quota = QuotaService::new(
        pg(&pool),
        ConfigLoader::new(pg_read(&pool), redis.clone()),
        ConfigUpdater::new(pg(&pool), redis.clone()),
        MembershipQueryService::new(pg_read(&pool)),
    );
    let grants = GrantService::new(redis.clone(), publisher().await);
    let transfers = TransferService::new(pg(&pool), bucket.clone(), quota.clone());
    let tasks = TaskService::new(pg(&pool), redis.clone(), grants.clone(), transfers);
    let media = Storage::new(pg(&pool), bucket, quota);
    let resolver = PermissionResolver::new(pg_read(&pool), redis);
    let member = root(&pool).await;
    Env {
        pool,
        store,
        tasks,
        grants,
        media,
        resolver,
        member,
    }
}

fn key(text: &str) -> ObjectKey {
    ObjectKey::parse(text).unwrap()
}

/// A job reading `in/<input>/<path>`.
fn probe(input: &str, path: &str) -> Job {
    Job::Ffprobe(FfprobeJob {
        file: InputRef {
            input: InputName::new(input.into()).unwrap(),
            path: RelPath::new(path.into()).unwrap(),
        },
    })
}

impl Env {
    async fn guard(&self) -> RunnerGuard {
        #[allow(clippy::disallowed_methods)]
        let caller = Caller::new(
            Subject::Member(self.member.0),
            Uuid::now_v7(),
            SystemTime::now(),
            vec![AuthMethod::Password],
        );
        base::rpc::guard::<_, RunnerRule>(&self.resolver, caller, Organization)
            .await
            .unwrap()
    }

    async fn put(&self, name: &str, body: &'static [u8]) {
        self.media
            .process(PutObject {
                member: self.member,
                key: key(name),
                body: Bytes::from_static(body),
            })
            .await
            .unwrap();
    }

    async fn grant(&self, prefix: &str, access: GrantAccess) -> Grant {
        let token = self
            .grants
            .process(IssueGrant::<Media>::directory(
                self.member,
                prefix.into(),
                access,
                "test:label".into(),
            ))
            .await
            .unwrap();
        Grant::Token(token)
    }

    /// Queue `job`, reading `disc/` as its input `disc` and writing into
    /// `output`.
    async fn queue_job(&self, job: Job, output: &str) -> Result<Uuid, Error> {
        let input = self.grant("disc/", GrantAccess::Read).await;
        let output = self.grant(output, GrantAccess::Write).await;
        self.tasks
            .process(QueueTask {
                member: self.member,
                job,
                inputs: vec![("disc".into(), input)],
                output,
            })
            .await
            .map(|task| task.id)
    }

    /// Queue a task reading `disc/a.m2ts` and writing into `output`.
    async fn queue(&self, output: &str) -> Result<Uuid, Error> {
        self.queue_job(probe("disc", "a.m2ts"), output).await
    }

    async fn state(&self, id: Uuid) -> ai_background_task::entities::db::task::TaskEntity {
        self.tasks
            .process(GetTask {
                member: self.member,
                id,
            })
            .await
            .unwrap()
    }

    async fn object_rows(&self, prefix: &str) -> i64 {
        sqlx::query_scalar(
            r#"SELECT count(*) FROM "service_storage"."object" WHERE starts_with("key", $1)"#,
        )
        .bind(prefix)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_oldest_queued_task_is_claimed_once(pool: PgPool) {
    let member = root(&pool).await;
    let db = pg(&pool);
    let job = probe("disc", "a.m2ts");
    let queued = db
        .process(InsertTask {
            id: Uuid::now_v7(),
            member,
            job: job.clone(),
            inputs: vec![],
            output_scope: "test_media".into(),
            output_base: "out/".into(),
            label: String::new(),
            at: utc(SystemTime::now()),
        })
        .await
        .unwrap();
    assert_eq!(queued.tool, Tool::Ffprobe);
    let claim = || ClaimTask {
        lease: Uuid::now_v7(),
        at: utc(SystemTime::now()),
        expires_at: utc(SystemTime::now() + LEASE),
    };
    let (first, second) = tokio::join!(db.process(claim()), db.process(claim()));
    let claimed: Vec<_> = [first.unwrap(), second.unwrap()]
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].job.0, job);
    let leased = db
        .process(FindTaskById { id: claimed[0].id })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(leased.state, TaskState::Running);
    assert_eq!(leased.attempts, 1);
    assert!(db.process(claim()).await.unwrap().is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_job_reads_only_the_inputs_of_its_task(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let queued = env.queue_job(probe("other", "a.m2ts"), "out/").await;
    assert!(matches!(queued, Err(Error::Job(_))), "{queued:?}");
    // Nothing was queued: the directory is still free.
    env.queue("out/").await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_task_is_queued_claimed_and_finished(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let id = env.queue("out/").await.unwrap();

    let order = env
        .tasks
        .process(Claim {
            guard: env.guard().await,
            version: "test".into(),
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(order.id, id);
    assert_eq!(order.job, probe("disc", "a.m2ts"));
    assert_eq!(order.inputs.len(), 1);
    let (name, objects) = &order.inputs[0];
    assert_eq!(name, "disc");
    assert_eq!(objects[0].rel, "a.m2ts");
    assert_eq!(
        objects[0].bucket_path,
        format!("{}/test_media/disc/a.m2ts", env.member.0)
    );

    let reserved = env
        .tasks
        .process(ReserveOutputs {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            outputs: vec![("a.mkv".into(), 5)],
        })
        .await
        .unwrap();
    assert_eq!(reserved[0].0, "a.mkv");
    env.store
        .put(
            &Path::from(reserved[0].1.as_str()),
            Bytes::from_static(b"12345").into(),
        )
        .await
        .unwrap();
    env.tasks
        .process(Finish {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            outcome: Outcome::Succeeded,
            log_tail: "done".into(),
        })
        .await
        .unwrap();

    let task = env.state(id).await;
    assert_eq!(task.state, TaskState::Succeeded);
    assert_eq!(task.outputs.len(), 1);
    assert_eq!(task.outputs[0].path, "a.mkv");
    assert_eq!(task.log_tail, "done");
    let stored = env
        .media
        .process(StatObject {
            member: env.member,
            key: key("out/a.mkv"),
        })
        .await
        .unwrap();
    assert_eq!(stored.unwrap().size_bytes, 5);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_second_task_cannot_write_into_the_same_directory(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    env.queue("out/").await.unwrap();
    let second = env.queue("out/").await;
    assert!(matches!(second, Err(Error::OutputBusy)), "{second:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_non_empty_output_directory_is_refused(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    env.put("out/old.mkv", b"old").await;
    let queued = env.queue("out/").await;
    assert!(matches!(queued, Err(Error::OutputNotEmpty)), "{queued:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_report_with_an_old_lease_is_refused(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let id = env.queue("out/").await.unwrap();
    env.tasks
        .process(Claim {
            guard: env.guard().await,
            version: "test".into(),
        })
        .await
        .unwrap()
        .unwrap();
    let reported = env
        .tasks
        .process(Report {
            guard: env.guard().await,
            task: id,
            lease: Uuid::now_v7(),
            progress: String::new(),
            log_tail: String::new(),
        })
        .await;
    assert!(matches!(reported, Err(Error::LeaseLost)), "{reported:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cancel_reaches_the_runner_in_its_next_report(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let id = env.queue("out/").await.unwrap();
    let order = env
        .tasks
        .process(Claim {
            guard: env.guard().await,
            version: "test".into(),
        })
        .await
        .unwrap()
        .unwrap();
    let first = env
        .tasks
        .process(Report {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            progress: "frame=10".into(),
            log_tail: String::new(),
        })
        .await
        .unwrap();
    assert!(!first);
    let cancelled = env
        .tasks
        .process(CancelTask {
            member: env.member,
            id,
        })
        .await
        .unwrap();
    assert!(cancelled);
    let second = env
        .tasks
        .process(Report {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            progress: "frame=20".into(),
            log_tail: String::new(),
        })
        .await
        .unwrap();
    assert!(second);
    assert_eq!(env.state(id).await.progress, "frame=20");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_runner_stays_connected_while_it_runs_a_task(pool: PgPool) {
    // The other tests' claims mark the runner in database 0.
    let redis = redis_at(format!("{}/1", redis_url().trim_end_matches('/'))).await;
    let env = env_on(pool, redis.clone()).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let id = env.queue("out/").await.unwrap();
    let expire = || async {
        redis.process(RUNNER_SEEN.remove(RUNNER_KEY)).await.unwrap();
        assert!(!env.tasks.process(RunnerOnline).await.unwrap());
    };

    expire().await;
    let order = env
        .tasks
        .process(Claim {
            guard: env.guard().await,
            version: "test".into(),
        })
        .await
        .unwrap()
        .unwrap();
    assert!(env.tasks.process(RunnerOnline).await.unwrap());

    expire().await;
    env.tasks
        .process(Report {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            progress: "frame=10".into(),
            log_tail: String::new(),
        })
        .await
        .unwrap();
    assert!(env.tasks.process(RunnerOnline).await.unwrap());

    expire().await;
    env.tasks
        .process(Finish {
            guard: env.guard().await,
            task: id,
            lease: order.lease,
            outcome: Outcome::Succeeded,
            log_tail: String::new(),
        })
        .await
        .unwrap();
    assert!(env.tasks.process(RunnerOnline).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_expired_task_is_requeued_then_failed(pool: PgPool) {
    let env = env(pool).await;
    env.put("disc/a.m2ts", b"m2ts").await;
    let id = env.queue("out/").await.unwrap();
    let job = RequeueExpiredTasks::new(env.tasks.clone());
    for attempt in 1..=3 {
        let order = env
            .tasks
            .process(Claim {
                guard: env.guard().await,
                version: "test".into(),
            })
            .await
            .unwrap()
            .unwrap_or_else(|| panic!("attempt {attempt} claimed nothing"));
        env.tasks
            .process(ReserveOutputs {
                guard: env.guard().await,
                task: id,
                lease: order.lease,
                outputs: vec![("a.mkv".into(), 5)],
            })
            .await
            .unwrap();
        assert_eq!(env.object_rows("out/").await, 1);
        job.process(CronTick {
            run: 0,
            fired_at: SystemTime::now() + LEASE * 2,
        })
        .await
        .unwrap();
        assert_eq!(env.object_rows("out/").await, 0);
    }
    let task = env.state(id).await;
    assert_eq!(task.state, TaskState::Failed);
    assert_eq!(task.attempts, 3);
    assert_eq!(task.failure, Some(Failure::RunnerLost));
    assert_eq!(
        Failure::RunnerLost.sentence(),
        "the runner stopped answering"
    );
}
