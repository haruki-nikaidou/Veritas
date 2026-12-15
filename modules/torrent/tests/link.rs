//! The agent and the server, linked: the agent's reports reach the hub and
//! the catalog, the server's commands reach qBittorrent, and the server
//! notices the agent leaving.
//!
//! Needs PostgreSQL (`DATABASE_URL`; the test gets a fresh database), Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`) and Meilisearch
//! (`MEILISEARCH_URL`, default `http://127.0.0.1:7700`, with
//! `MEILISEARCH_API_KEY`).

#![cfg(all(feature = "server", feature = "agent"))]

use app_protobuf::torrent::api::agent_service_server::AgentServiceServer;
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use membership::entities::db::role::RoleId;
use membership::services::resolver::PermissionResolver;
use rebac::{AuthMethod, Caller, Subject};
use serde_json::json;
use sqlx::PgPool;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio_util::sync::CancellationToken;
use tonic::Request;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;
use torrent::agent::{AgentConfig, Poll, SyncData, Version};
use torrent::error::Error;
use torrent::model::{Command, CommandOutcome, InfoHash, ManageAction, ManageKind};
use torrent::rpc::api::AgentRpc;
use torrent::services::catalog::CatalogService;
use torrent::services::hub::{AgentHub, Dispatch, HubSnapshot, Snapshot};
use torrent::services::link::AgentLinkService;
use uuid::Uuid;
use wakuwaku::deps::meilisearch_sdk::client::Client;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const ALPHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BETA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// A qBittorrent with two torrents, which records the commands it is given
/// and refuses them while `refuse` is set.
#[derive(Clone, Default)]
struct FakeQbit {
    commands: Arc<Mutex<Vec<Command>>>,
    refuse: Arc<AtomicBool>,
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
        self.commands.lock().unwrap().push(command);
        Ok(if self.refuse.load(Ordering::Relaxed) {
            CommandOutcome::Error("Torrent not found".to_owned())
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

/// `AgentService` on a local port, every call made by a root member (as
/// `auth`'s layer would authenticate the agent's service account).
async fn serve(pool: &PgPool) -> (AgentHub, SocketAddr) {
    let connection = redis::Client::open(
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into()),
    )
    .unwrap()
    .get_connection_manager()
    .await
    .unwrap();
    let redis: RedisDb<ReadWrite> = Db::new(RedisSource::new(connection));
    let meili = Client::new(
        std::env::var("MEILISEARCH_URL").unwrap_or_else(|_| "http://127.0.0.1:7700".into()),
        std::env::var("MEILISEARCH_API_KEY").ok(),
    )
    .unwrap();

    let hub = AgentHub::new();
    let catalog = CatalogService::new(
        Db::new(PgSource::new(pool.clone())),
        Db::new(MeiliSource::new(meili)),
    );
    let rpc = AgentRpc::new(
        AgentLinkService::new(hub.clone(), catalog),
        PermissionResolver::new(Db::new(PgSource::new(pool.clone())), redis),
        CancellationToken::new(),
    );
    let caller = root(pool).await;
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
    (hub, addr)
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
    let (hub, addr) = serve(&pool).await;
    let qbit = FakeQbit::default();
    let shutdown = CancellationToken::new();
    let agent = tokio::spawn(torrent::agent::run(
        AgentConfig {
            api_url: format!("http://{addr}").parse().unwrap(),
            secret: "svc_not_checked_here".to_owned(),
            poll_interval: Duration::from_millis(20),
        },
        qbit.clone(),
        shutdown.clone(),
    ));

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
