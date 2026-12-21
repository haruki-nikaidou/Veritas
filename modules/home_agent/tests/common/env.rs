//! The whole home agent over a scripted model, an in-memory bucket and the
//! test services, for one root member.

use super::{
    caller, make_root, member, pg, pg_read, publisher, redis, redis_url, sync_permissions,
};
use ai_agent::entities::db::budget::UpsertMemberBudget;
use ai_agent::services::embedding::EmbeddingService;
use ai_agent::services::gateway::{ModelGateway, ResolvedModel};
use ai_agent::services::memory::MemoryService;
use ai_agent::services::run::AgentService;
use ai_agent::services::spend::SpendService;
use ai_agent::utils::cost::Prices;
use ai_background_task::services::task::TaskService;
use ai_toolset::{
    Effect, NoArgs, OnOrganization, Operation, Operations, Proof, ToolError, Toolbox, Toolsets,
    toolset,
};
use auth::services::authenticate::Authenticator;
use auth::services::secret::ServiceAccountSecretService;
use auth::services::session::{
    CreateSession as AuthCreateSession, SessionService as AuthSessionService,
};
use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, ConfigUpdater};
use home_agent::entities::db::session::{SessionEntity, SessionId};
use home_agent::entities::redis::turn::TurnChunk;
use home_agent::error::Error;
use home_agent::services::files::FilesService;
use home_agent::services::memory::MemoryBank;
use home_agent::services::mounts::{Directories, SkillFiles};
use home_agent::services::notice::NoticeService;
use home_agent::services::session::{CreateSession, SessionService};
use home_agent::services::skills::SkillService;
use home_agent::services::turn::{SendMessage, SubscribeTurn, TurnId, TurnService};
use home_agent::services::web::WebService;
use home_agent::services::{UseGuard, UseRule};
use home_agent::utils::net::{fetch_client, search_client};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use object_store::memory::InMemory;
use rebac::{Action, AuthMethod, Caller, Organization, Subject};
use rig::completion::Usage;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::{Value, json};
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::scope::{HomeFiles, SessionFiles};
use service_storage::services::bucket::Bucket;
use service_storage::services::grant::GrantService;
use service_storage::services::quota::QuotaService;
use service_storage::services::storage::Storage;
use service_storage::services::transfer::TransferService;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
use time::macros::datetime;
use tokio::sync::Notify;
use uuid::Uuid;
use wakuwaku::entity::ReadWrite;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::proof::{CheckOrder, Predicate, ValidateContext, ValidateError, prove};

/// What the fake toolset's rule is proven in: nothing, as anyone may use it.
pub struct Open;

impl ValidateContext for Open {
    type IoError = ToolError;
}

pub struct Anyone;

impl Predicate<Action<Organization>> for Anyone {
    type Ctx = Open;

    async fn check(
        _: &Action<Organization>,
        _: &Open,
        _: CheckOrder,
    ) -> Result<Self, ValidateError<ToolError>> {
        Ok(Self)
    }
}

/// A toolset counting its `remove`s; `wait` signals `waiting`, then takes
/// three seconds; `echo` answers its argument.
pub struct Fake {
    pub removes: Arc<AtomicUsize>,
    pub waiting: Arc<Notify>,
    open: Open,
}

impl Toolbox for Fake {
    const NAMESPACE: &'static str = "fake";
    const DESCRIPTION: &'static str = "A test toolset.";
    type Ctx = Open;

    fn ctx(&self) -> &Open {
        &self.open
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<Ping>()
            .with::<Remove>()
            .with::<Wait>()
            .with::<Echo>()
    }
}

struct Ping;

impl Operation<Fake> for Ping {
    const NAME: &'static str = "ping";
    const DESCRIPTION: &'static str = "Ping.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = String;
    type Scope = OnOrganization;
    type Rule = Anyone;

    async fn run(_: &Fake, _: Proof<Fake, Self>, _: NoArgs) -> Result<String, ToolError> {
        Ok("pong".to_owned())
    }
}

struct Remove;

impl Operation<Fake> for Remove {
    const NAME: &'static str = "remove";
    const DESCRIPTION: &'static str = "Remove for good.";
    const EFFECT: Effect = Effect::Destroy;
    type Args = Value;
    type Output = String;
    type Scope = OnOrganization;
    type Rule = Anyone;

    async fn run(fake: &Fake, _: Proof<Fake, Self>, _: Value) -> Result<String, ToolError> {
        fake.removes.fetch_add(1, Ordering::SeqCst);
        Ok("removed".to_owned())
    }
}

struct Wait;

impl Operation<Fake> for Wait {
    const NAME: &'static str = "wait";
    const DESCRIPTION: &'static str = "Take a while.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = String;
    type Scope = OnOrganization;
    type Rule = Anyone;

    async fn run(fake: &Fake, _: Proof<Fake, Self>, _: NoArgs) -> Result<String, ToolError> {
        fake.waiting.notify_one();
        tokio::time::sleep(Duration::from_secs(3)).await;
        Ok("waited".to_owned())
    }
}

struct Echo;

impl Operation<Fake> for Echo {
    const NAME: &'static str = "echo";
    const DESCRIPTION: &'static str = "Echo.";
    const EFFECT: Effect = Effect::Read;
    type Args = Value;
    type Output = Value;
    type Scope = OnOrganization;
    type Rule = Anyone;

    async fn run(_: &Fake, _: Proof<Fake, Self>, args: Value) -> Result<Value, ToolError> {
        Ok(args)
    }
}

pub struct Env {
    pub pool: PgPool,
    pub redis: RedisDb<ReadWrite>,
    pub resolver: PermissionResolver,
    pub model: MockCompletionModel,
    pub removes: Arc<AtomicUsize>,
    /// Signalled when a script calls `fake.wait`.
    pub waiting: Arc<Notify>,
    pub sessions: SessionService,
    pub turns: TurnService,
    pub files: FilesService,
    pub skills: SkillService,
    pub session_files: Storage<SessionFiles>,
    pub directories: Storage<Directories>,
    pub grants: GrantService,
    pub tasks: TaskService,
    pub notices: NoticeService,
    pub auth_sessions: AuthSessionService,
    /// Root, with a budget and a storage limit.
    pub root: MemberId,
    /// Root's live sign-in session: the credential of its guards.
    pub sign_in: Uuid,
}

pub fn usage(input: u64, output: u64) -> Usage {
    let mut usage = Usage::default();
    usage.input_tokens = Some(input);
    usage.output_tokens = Some(output);
    usage
}

/// A model turn answering `text`.
pub fn answer(text: &str) -> Vec<MockStreamEvent> {
    vec![
        MockStreamEvent::text(text),
        MockStreamEvent::final_response(usage(10, 2)),
    ]
}

/// A model turn running `code`.
pub fn script(id: &str, code: &str) -> Vec<MockStreamEvent> {
    vec![
        MockStreamEvent::tool_call(id, "run_script", json!({ "code": code })),
        MockStreamEvent::final_response(usage(10, 2)),
    ]
}

/// A model turn saying `text`, then running `code`.
pub fn say_then_script(text: &str, id: &str, code: &str) -> Vec<MockStreamEvent> {
    vec![
        MockStreamEvent::text(text),
        MockStreamEvent::tool_call(id, "run_script", json!({ "code": code })),
        MockStreamEvent::final_response(usage(10, 2)),
    ]
}

/// A home agent whose model answers with `turns`.
pub async fn env(pool: PgPool, turns: Vec<Vec<MockStreamEvent>>) -> Env {
    let redis = redis().await;
    sync_permissions(&pool, redis.clone()).await;
    let hub = WatchHub::connect(redis::Client::open(redis_url()).unwrap())
        .await
        .unwrap();
    let config = ConfigLoader::new(pg_read(&pool), redis.clone());
    let model = MockCompletionModel::from_stream_turns(turns);
    let gateway = ModelGateway::fixed(ResolvedModel {
        provider: "anthropic".into(),
        model: "mock".into(),
        prices: Prices {
            input: 1_000_000,
            output: 1_000_000,
            cached_input: 0,
            cache_write: 0,
        },
        handle: model.clone().into(),
    });
    let spend = SpendService::new(
        pg(&pool),
        config.clone(),
        ConfigUpdater::new(pg(&pool), redis.clone()),
        MembershipQueryService::new(pg_read(&pool)),
    );
    let publisher = publisher().await;
    let removes = Arc::new(AtomicUsize::new(0));
    let waiting = Arc::new(Notify::new());
    let toolsets = Toolsets::new(vec![toolset(Fake {
        removes: removes.clone(),
        waiting: waiting.clone(),
        open: Open,
    })]);
    let agents = AgentService::new(
        publisher.clone(),
        config.clone(),
        gateway,
        spend.clone(),
        toolsets.clone(),
    );
    let quota = QuotaService::new(
        pg(&pool),
        config.clone(),
        ConfigUpdater::new(pg(&pool), redis.clone()),
        MembershipQueryService::new(pg_read(&pool)),
    );
    let bucket = Bucket::fixed(Arc::new(InMemory::new()));
    let session_files: Storage<SessionFiles> =
        Storage::new(pg(&pool), bucket.clone(), quota.clone());
    let directories: Storage<Directories> = Storage::new(pg(&pool), bucket.clone(), quota.clone());
    let grants = GrantService::new(redis.clone(), publisher.clone());
    let transfers = TransferService::new(pg(&pool), bucket.clone(), quota.clone());
    let files = FilesService::new(
        pg_read(&pool),
        redis.clone(),
        session_files.clone(),
        Storage::<HomeFiles>::new(pg(&pool), bucket.clone(), quota.clone()),
        Storage::<SkillFiles>::new(pg(&pool), bucket, quota),
        directories.clone(),
        grants.clone(),
        transfers.clone(),
    );
    let skills = SkillService::new(files.clone(), redis.clone());
    let bank = MemoryBank::new(
        pg(&pool),
        EmbeddingService::new(
            pg_read(&pool),
            None,
            config.clone(),
            spend,
            publisher.clone(),
        ),
    );
    let web = WebService::new(
        pg(&pool),
        None,
        fetch_client().unwrap(),
        search_client().unwrap(),
    );
    let tasks = TaskService::new(pg(&pool), redis.clone(), grants.clone(), transfers);
    let sessions = SessionService::new(
        pg(&pool),
        redis.clone(),
        agents.clone(),
        toolsets,
        files.clone(),
        web.clone(),
        tasks.clone(),
    );
    let resolver = PermissionResolver::new(pg_read(&pool), redis.clone());
    let auth_sessions =
        AuthSessionService::new(pg(&pool), redis.clone(), publisher.clone(), config.clone());
    let authenticator = Authenticator::new(
        auth_sessions.clone(),
        ServiceAccountSecretService::new(pg(&pool), redis.clone(), publisher.clone()),
        resolver.clone(),
        config.clone(),
    );
    let notices = NoticeService::new(pg(&pool), authenticator, resolver.clone());
    let turns = TurnService::new(
        pg(&pool),
        redis.clone(),
        hub,
        config,
        agents,
        MemoryService::new(pg_read(&pool), None),
        bank,
        files.clone(),
        skills.clone(),
        web,
        tasks.clone(),
        notices.clone(),
        publisher,
    );
    let root = member(&pool, "root").await;
    let sign_in = auth_sessions
        .process(AuthCreateSession {
            member: root,
            methods: vec![AuthMethod::Passkey],
            ip: None,
            user_agent: None,
        })
        .await
        .unwrap()
        .session
        .id;
    let env = Env {
        pool,
        redis,
        resolver,
        model,
        removes,
        waiting,
        sessions,
        turns,
        files,
        skills,
        session_files,
        directories,
        grants,
        tasks,
        notices,
        auth_sessions,
        root,
        sign_in,
    };
    env.provision(root).await;
    env
}

impl Env {
    /// Make `member` root, with a budget and 10 MiB of storage.
    pub async fn provision(&self, member: MemberId) {
        make_root(&self.pool, member).await;
        pg(&self.pool)
            .process(UpsertMemberBudget {
                member,
                monthly_micro_usd: 1_000_000,
                at: datetime!(2026-01-01 00:00),
            })
            .await
            .unwrap();
        pg(&self.pool)
            .process(UpsertMemberQuota {
                member,
                limit_bytes: 10 * 1024 * 1024,
                at: datetime!(2026-01-01 00:00),
            })
            .await
            .unwrap();
    }

    /// A guard of `member`; root's is signed in as [`Env::sign_in`].
    pub async fn guard(&self, member: MemberId) -> UseGuard {
        let caller = if member == self.root {
            #[allow(clippy::disallowed_methods)]
            Caller::new(
                Subject::Member(member.0),
                self.sign_in,
                SystemTime::now(),
                vec![AuthMethod::Passkey],
            )
        } else {
            caller(member)
        };
        prove::<_, UseRule>(
            Action::new(caller, Organization),
            &self.resolver,
            CheckOrder::Sequential,
        )
        .await
        .unwrap()
    }

    /// A session of `member` with the `fake` toolset.
    pub async fn session(&self, member: MemberId) -> SessionEntity {
        let guard = self.guard(member).await;
        self.sessions
            .process(CreateSession {
                guard,
                model: None,
                reasoning: None,
                toolsets: vec!["fake".into()],
                internet: false,
            })
            .await
            .unwrap()
    }

    pub async fn send(&self, session: SessionId, text: &str) -> Result<TurnId, Error> {
        let guard = self.guard(self.root).await;
        self.turns
            .process(SendMessage {
                guard,
                session,
                text: text.into(),
                attachments: vec![],
            })
            .await
    }

    /// Every event of `turn`, to its end.
    pub async fn chunks(&self, session: SessionId, turn: TurnId) -> Vec<TurnChunk> {
        let guard = self.guard(self.root).await;
        let mut subscription = self
            .turns
            .process(SubscribeTurn {
                guard,
                session,
                turn,
                from: 0,
            })
            .await
            .unwrap();
        let mut chunks = Vec::new();
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(30), subscription.next())
            .await
            .expect("the turn went quiet")
            .unwrap()
        {
            chunks.push(chunk);
        }
        chunks
    }

    /// Wait until no turn of `session` holds its lock.
    pub async fn settle(&self, session: SessionId) {
        use home_agent::entities::redis::turn::LIVE_TURN;
        for _ in 0..100 {
            let live = self
                .redis
                .process(LIVE_TURN.get(session.0.as_bytes()))
                .await
                .unwrap();
            if live.is_none() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the turn never ended");
    }
}

/// The outputs of the tool results among `chunks`.
pub fn results(chunks: &[TurnChunk]) -> Vec<String> {
    chunks
        .iter()
        .filter_map(|chunk| match chunk {
            TurnChunk::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .collect()
}
