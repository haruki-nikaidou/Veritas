//! The agent and the server, linked: the agent's reports reach the hub and
//! the catalog, the server's commands reach qBittorrent, the server notices
//! the agent leaving, and chosen files of a torrent are copied into a
//! member's storage.
//!
//! Needs PostgreSQL (`DATABASE_URL`; the test gets a fresh database), Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`), Meilisearch
//! (`MEILISEARCH_URL`, default `http://127.0.0.1:7700`, with
//! `MEILISEARCH_API_KEY`) and Iggy (`IGGY_URL`, default
//! `iggy://iggy:iggy@127.0.0.1:8090`; stream `IGGY_STREAM`, default `airi`).

#![cfg(all(feature = "server", feature = "agent"))]

use app_protobuf::torrent::api::agent_service_server::AgentServiceServer;
use base::entities::redis::RedisDb;
use base::rpc::guard;
use base::services::config::{ConfigLoader, ConfigUpdater};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::entities::db::role::RoleId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use object_store::ObjectStore;
use object_store::memory::InMemory;
use rebac::{AuthMethod, Caller, Organization, Subject};
use serde_json::json;
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::scope::Scope;
use service_storage::services::bucket::Bucket;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, IssueGrant};
use service_storage::services::quota::{Allowance, QuotaService};
use service_storage::services::transfer::TransferService;
use service_storage::utils::time::utc;
use sqlx::PgPool;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio_util::sync::CancellationToken;
use tonic::Request;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;
use torrent::agent::{AgentConfig, Poll, SyncData, Version};
use torrent::entities::db::file_copy::{CopyFailureReason, CopyState, FileCopyEntity};
use torrent::error::Error;
use torrent::model::{
    Command, CommandOutcome, FilePriority, InfoHash, ManageAction, ManageKind, TorrentDetail,
    TorrentFile, TorrentProperties,
};
use torrent::rpc::api::AgentRpc;
use torrent::services::Base;
use torrent::services::catalog::CatalogService;
use torrent::services::copy::{CopyFiles, CopyService, GetCopy};
use torrent::services::hub::{AgentHub, Dispatch, HubSnapshot, Snapshot};
use torrent::services::link::AgentLinkService;
use uuid::Uuid;
use wakuwaku::deps::iggy::prelude::{Client as _, IggyClient};
use wakuwaku::deps::meilisearch_sdk::client::Client;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::iggy::Publisher;

const ALPHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BETA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// A qBittorrent with two torrents, which records the commands it is given
/// and refuses them while `refuse` is set. `GetDetail` answers `detail`.
#[derive(Clone, Default)]
struct FakeQbit {
    commands: Arc<Mutex<Vec<Command>>>,
    refuse: Arc<AtomicBool>,
    detail: Arc<Mutex<TorrentDetail>>,
}

impl Processor<Poll> for FakeQbit {
    type Output = SyncData;
    type Error = Infallible;

    async fn process(&self, poll: Poll) -> Result<SyncData, Infallible> {
        // Everything on the first poll, then nothing new.
        let data = if poll.rid == 0 {
            json!({
                "rid": 1,
                "full_update": true,
                "torrents": {
                    ALPHA: { "name": "alpha", "state": "downloading", "added_on": 1 },
                    BETA: { "name": "beta", "state": "stoppedUP", "added_on": 2 },
                },
            })
        } else {
            json!({ "rid": 1 })
        };
        Ok(serde_json::from_value(data).unwrap())
    }
}

impl Processor<Version> for FakeQbit {
    type Output = String;
    type Error = Infallible;

    async fn process(&self, _: Version) -> Result<String, Infallible> {
        Ok("v5.0.0".to_owned())
    }
}

impl Processor<Command> for FakeQbit {
    type Output = CommandOutcome;
    type Error = Infallible;

    async fn process(&self, command: Command) -> Result<CommandOutcome, Infallible> {
        let detail = matches!(command, Command::GetDetail(_));
        self.commands.lock().unwrap().push(command);
        Ok(if self.refuse.load(Ordering::Relaxed) {
            CommandOutcome::Error("Torrent not found".to_owned())
        } else if detail {
            CommandOutcome::Detail(self.detail.lock().unwrap().clone())
        } else {
            CommandOutcome::Done
        })
    }
}

/// An active member holding root: it holds every permission.
async fn root(pool: &PgPool) -> Caller {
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
    #[allow(clippy::disallowed_methods)]
    Caller::new(
        Subject::Member(id),
        Uuid::now_v7(),
        SystemTime::now(),
        vec![AuthMethod::Password],
    )
}

/// The server end: the hub, `AgentService` on a local port with every call
/// made by a root member (as `auth`'s layer would authenticate the agent's
/// service account), and the copies over an in-memory bucket.
struct Stack {
    hub: AgentHub,
    addr: SocketAddr,
    root: Caller,
    resolver: PermissionResolver,
    copies: CopyService,
    grants: GrantService,
    quota: QuotaService,
    store: Arc<InMemory>,
}

async fn serve(pool: &PgPool) -> Stack {
    let redis = || async {
        let connection = redis::Client::open(
            std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into()),
        )
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
        let redis: RedisDb<ReadWrite> = Db::new(RedisSource::new(connection));
        redis
    };
    let pg = || Db::<PgSource, ReadWrite>::new(PgSource::new(pool.clone()));
    let meili = Client::new(
        std::env::var("MEILISEARCH_URL").unwrap_or_else(|_| "http://127.0.0.1:7700".into()),
        std::env::var("MEILISEARCH_API_KEY").ok(),
    )
    .unwrap();
    let iggy = IggyClient::from_connection_string(
        &std::env::var("IGGY_URL").unwrap_or_else(|_| "iggy://iggy:iggy@127.0.0.1:8090".into()),
    )
    .unwrap();
    iggy.connect().await.unwrap();
    let publisher = Publisher::new(
        Arc::new(iggy),
        &std::env::var("IGGY_STREAM").unwrap_or_else(|_| "airi".into()),
    )
    .unwrap();

    let store = Arc::new(InMemory::new());
    let quota = QuotaService::new(
        pg(),
        ConfigLoader::new(Db::new(PgSource::new(pool.clone())), redis().await),
        ConfigUpdater::new(pg(), redis().await),
        MembershipQueryService::new(Db::new(PgSource::new(pool.clone()))),
    );
    let grants = GrantService::new(redis().await, publisher);
    let transfers = TransferService::new(pg(), Bucket::fixed(store.clone()), quota.clone());
    let hub = AgentHub::new();
    let catalog = CatalogService::new(pg(), Db::new(MeiliSource::new(meili)));
    let copies = CopyService::new(pg(), hub.clone(), grants.clone(), transfers);
    let resolver = PermissionResolver::new(Db::new(PgSource::new(pool.clone())), redis().await);
    let rpc = AgentRpc::new(
        AgentLinkService::new(hub.clone(), catalog, copies.clone()),
        resolver.clone(),
        CancellationToken::new(),
    );
    let root = root(pool).await;
    pg().process(UpsertMemberQuota {
        member: member_of(&root),
        limit_bytes: 1 << 30,
        at: utc(SystemTime::now().into()),
    })
    .await
    .unwrap();
    let caller = root.clone();
    let service = AgentServiceServer::with_interceptor(rpc, move |mut request: Request<()>| {
        request.extensions_mut().insert(caller.clone());
        Ok(request)
    });

    let incoming = TcpIncoming::bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let addr = incoming.local_addr().unwrap();
    tokio::spawn(
        Server::builder()
            .add_service(service)
            .serve_with_incoming(incoming),
    );
    Stack {
        hub,
        addr,
        root,
        resolver,
        copies,
        grants,
        quota,
        store,
    }
}

/// The agent, linked to `stack`, uploading to `store`.
fn agent(
    stack: &Stack,
    qbit: &FakeQbit,
    store: Option<Arc<dyn ObjectStore>>,
    shutdown: &CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(torrent::agent::run(
        AgentConfig {
            api_url: format!("http://{}", stack.addr).parse().unwrap(),
            secret: "svc_not_checked_here".to_owned(),
            poll_interval: Duration::from_millis(20),
            store,
        },
        qbit.clone(),
        shutdown.clone(),
    ))
}

/// The hub's snapshot once it satisfies `ready`; panics after ten seconds.
async fn snapshot_when(hub: &AgentHub, ready: impl Fn(&HubSnapshot) -> bool) -> HubSnapshot {
    for _ in 0..500 {
        let snapshot = hub.process(Snapshot).await.unwrap();
        if ready(&snapshot) {
            return snapshot;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the hub never reached the expected state");
}

fn stop(hash: &str) -> Dispatch {
    Dispatch {
        command: Command::Manage(ManageAction {
            hashes: vec![InfoHash::parse(hash).unwrap()],
            kind: ManageKind::Stop,
        }),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_agent_reports_obeys_and_is_missed_when_it_leaves(pool: PgPool) {
    let stack = serve(&pool).await;
    let hub = stack.hub.clone();
    let qbit = FakeQbit::default();
    let shutdown = CancellationToken::new();
    let agent = agent(&stack, &qbit, None, &shutdown);

    // What the agent polled is the hub's state.
    let snapshot = snapshot_when(&hub, |snapshot| snapshot.torrents.len() == 2).await;
    assert!(snapshot.agent.connected && snapshot.agent.qbittorrent_reachable);
    assert_eq!(snapshot.agent.qbittorrent_version, "v5.0.0");
    let mut names: Vec<_> = snapshot
        .torrents
        .iter()
        .map(|torrent| torrent.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["alpha", "beta"]);

    // A command reaches qBittorrent and its answer comes back. The answer
    // travels behind the state updates, so the catalog has its rows by now.
    let done = hub.process(stop(ALPHA)).await.unwrap();
    assert_eq!(done, CommandOutcome::Done);
    assert_eq!(*qbit.commands.lock().unwrap(), [stop(ALPHA).command]);
    let rows: i64 = sqlx::query_scalar(r#"SELECT count(*) FROM "torrent"."torrent""#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 2);

    // What qBittorrent refuses fails the command with its words.
    qbit.refuse.store(true, Ordering::Relaxed);
    let refused = hub.process(stop(BETA)).await;
    assert!(
        matches!(&refused, Err(Error::Qbittorrent(message)) if message == "Torrent not found"),
        "{refused:?}"
    );

    // The agent leaves: the server notices, and keeps the last state.
    shutdown.cancel();
    agent.await.unwrap();
    let away = snapshot_when(&hub, |snapshot| !snapshot.agent.connected).await;
    assert_eq!(away.torrents.len(), 2);
}

/// The storage scope the tests copy into.
struct Disc;

impl Scope for Disc {
    const NAME: &'static str = "test_disc";
}

fn file(index: u32, name: &str, size: i64, progress: f64) -> TorrentFile {
    TorrentFile {
        index,
        name: name.to_owned(),
        size,
        progress,
        priority: FilePriority::default(),
        availability: 1.0,
    }
}

/// A fresh directory holding `files` (`name`, contents), and qBittorrent's
/// detail of torrent ALPHA saved there.
fn downloaded(files: &[(&str, &[u8])], progress: f64) -> (PathBuf, TorrentDetail) {
    let dir = std::env::temp_dir().join(Uuid::now_v7().to_string());
    let mut detail = TorrentDetail {
        properties: TorrentProperties {
            save_path: dir.to_string_lossy().into_owned(),
            ..TorrentProperties::default()
        },
        ..TorrentDetail::default()
    };
    for (index, (name, body)) in files.iter().enumerate() {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        detail.files.push(file(
            u32::try_from(index).unwrap(),
            name,
            i64::try_from(body.len()).unwrap(),
            progress,
        ));
    }
    (dir, detail)
}

fn member_of(caller: &Caller) -> MemberId {
    match caller.subject() {
        Subject::Member(id) => MemberId(id),
        other => panic!("not a member: {other:?}"),
    }
}

/// Start a copy of torrent ALPHA's `indexes` into `disc/` of the root
/// member, once the agent reported ALPHA.
async fn copy(
    stack: &Stack,
    indexes: Vec<u32>,
) -> Result<torrent::services::copy::CopyStarted, Error> {
    snapshot_when(&stack.hub, |snapshot| snapshot.torrents.len() == 2).await;
    let grant = stack
        .grants
        .process(IssueGrant::<Disc>::directory(
            member_of(&stack.root),
            "disc/".to_owned(),
            GrantAccess::Write,
            "test".to_owned(),
        ))
        .await
        .unwrap();
    let guard = guard::<_, Base>(&stack.resolver, stack.root.clone(), Organization)
        .await
        .unwrap();
    stack
        .copies
        .process(CopyFiles {
            guard,
            info_hash: InfoHash::parse(ALPHA).unwrap(),
            indexes,
            grant: Grant::Token(grant),
        })
        .await
}

/// Copy `id` once it ended; panics after ten seconds.
async fn ended(stack: &Stack, id: Uuid) -> FileCopyEntity {
    for _ in 0..500 {
        let guard = guard::<_, Base>(&stack.resolver, stack.root.clone(), Organization)
            .await
            .unwrap();
        let copy = stack.copies.process(GetCopy { guard, id }).await.unwrap();
        if copy.state != CopyState::Running {
            return copy;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the copy never ended");
}

async fn used(stack: &Stack) -> u64 {
    stack
        .quota
        .process(Allowance {
            member: member_of(&stack.root),
        })
        .await
        .unwrap()
        .used_bytes
}

async fn stored_keys(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        r#"SELECT "key" FROM "service_storage"."object"
           WHERE "stored_at" IS NOT NULL ORDER BY "key""#,
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn chosen_files_are_copied_into_storage(pool: PgPool) {
    let stack = serve(&pool).await;
    let (dir, detail) = downloaded(
        &[
            ("Show/BDMV/STREAM/00002.m2ts", b"hello"),
            ("Show/本編 01.mkv", b"abc"),
            ("Show/extra.txt", b"not copied"),
        ],
        1.0,
    );
    let qbit = FakeQbit::default();
    *qbit.detail.lock().unwrap() = detail;
    let shutdown = CancellationToken::new();
    let store: Arc<dyn ObjectStore> = stack.store.clone();
    let agent = agent(&stack, &qbit, Some(store), &shutdown);

    let started = copy(&stack, vec![0, 1]).await.unwrap();
    assert_eq!(started.files[0].path, "Show/BDMV/STREAM/00002.m2ts");
    let renamed = &started.files[1].path;
    assert!(
        renamed.starts_with("Show/___01-") && renamed.ends_with(".mkv"),
        "{renamed}"
    );

    let copy = ended(&stack, started.id).await;
    assert_eq!(copy.state, CopyState::Succeeded, "{copy:?}");
    assert_eq!(copy.bytes_total, 8);
    assert_eq!(copy.bytes_done, 8);
    let mut expected = vec![
        "disc/Show/BDMV/STREAM/00002.m2ts".to_owned(),
        format!("disc/{renamed}"),
    ];
    expected.sort();
    assert_eq!(stored_keys(&pool).await, expected);
    assert_eq!(used(&stack).await, 8);

    shutdown.cancel();
    agent.await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_copy_of_an_unfinished_file_is_refused(pool: PgPool) {
    let stack = serve(&pool).await;
    let (dir, detail) = downloaded(&[("Show/a.mkv", b"half")], 0.5);
    let qbit = FakeQbit::default();
    *qbit.detail.lock().unwrap() = detail;
    let shutdown = CancellationToken::new();
    let store: Arc<dyn ObjectStore> = stack.store.clone();
    let agent = agent(&stack, &qbit, Some(store), &shutdown);

    let refused = copy(&stack, vec![0]).await;
    assert!(matches!(refused, Err(Error::Incomplete)), "{refused:?}");
    assert_eq!(used(&stack).await, 0);

    shutdown.cancel();
    agent.await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_copy_without_a_storage_key_fails_and_frees_the_bytes(pool: PgPool) {
    let stack = serve(&pool).await;
    let (dir, detail) = downloaded(&[("Show/a.mkv", b"hello")], 1.0);
    let qbit = FakeQbit::default();
    *qbit.detail.lock().unwrap() = detail;
    let shutdown = CancellationToken::new();
    let agent = agent(&stack, &qbit, None, &shutdown);

    let started = copy(&stack, vec![0]).await.unwrap();
    let copy = ended(&stack, started.id).await;
    assert_eq!(copy.state, CopyState::Failed);
    assert_eq!(copy.failure, Some(CopyFailureReason::NoStorage));
    assert_eq!(used(&stack).await, 0);
    let rows: i64 = sqlx::query_scalar(r#"SELECT count(*) FROM "service_storage"."object""#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 0);

    shutdown.cancel();
    agent.await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
