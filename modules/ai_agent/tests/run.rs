//! Runs, end to end on a scripted model: their output reaches the Redis
//! stream buffer, the budget stops them, scripts reach the host objects,
//! and only the run's member may follow it.

mod common;

use ai_agent::entities::db::budget::UpsertMemberBudget;
use ai_agent::entities::redis::run::{FailureReason, RunChunk};
use ai_agent::error::Error;
use ai_agent::services::gateway::{ModelGateway, ResolvedModel};
use ai_agent::services::memory::MemoryService;
use ai_agent::services::run::{AgentProfile, AgentService, RunAgent, RunId, SubscribeRun};
use ai_agent::services::skill::SkillService;
use ai_agent::services::spend::SpendService;
use ai_agent::services::tools::HostFactory;
use ai_agent::services::{OwnRunGuard, UseGuard, UseRule};
use ai_agent::utils::cost::Prices;
use automation_script::{HostFuture, HostObject, MethodSpec};
use base::services::config::{ConfigLoader, ConfigUpdater};
use common::{caller, make_root, member, pg, publisher, redis, redis_url, sync_permissions};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::access::MemberObject;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use rebac::{Action, IsSelf, Organization};
use rig::completion::Usage;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use time::macros::datetime;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};
use wakuwaku::proof::{CheckOrder, prove};

/// An object counting its `ping`s.
struct Fake {
    pings: Arc<AtomicUsize>,
}

impl HostObject for Fake {
    fn name(&self) -> &'static str {
        "fake"
    }

    fn description(&self) -> &'static str {
        "A test object."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![MethodSpec {
            name: "ping",
            description: "Count a ping.",
            params: None,
        }]
    }

    fn call<'a>(&'a self, _: &'a str, _: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            self.pings.fetch_add(1, Ordering::SeqCst);
            Ok(json!("pong"))
        })
    }
}

struct FakeHosts {
    pings: Arc<AtomicUsize>,
}

impl HostFactory for FakeHosts {
    fn hosts(&self, _: &rebac::Caller) -> Vec<Arc<dyn HostObject>> {
        vec![Arc::new(Fake {
            pings: self.pings.clone(),
        })]
    }
}

const PROFILE: AgentProfile = AgentProfile {
    key: "test",
    instructions: "You are a test.",
    scripting: true,
    skills: false,
    memory: false,
};

struct Env {
    pool: PgPool,
    agents: AgentService,
    resolver: PermissionResolver,
    model: MockCompletionModel,
    pings: Arc<AtomicUsize>,
    /// Root, with a budget of its own of `budget_micro_usd`.
    root: MemberId,
}

/// A model answering with `turns`, priced at `prices`.
async fn env(pool: PgPool, turns: Vec<Vec<MockStreamEvent>>, prices: Prices) -> Env {
    let redis = redis().await;
    sync_permissions(&pool, redis.clone()).await;
    let hub = WatchHub::connect(redis::Client::open(redis_url()).unwrap())
        .await
        .unwrap();
    let read_only = || Db::<PgSource, ReadOnly>::new(PgSource::new(pool.clone()));
    let config = ConfigLoader::new(read_only(), redis.clone());
    let model = MockCompletionModel::from_stream_turns(turns);
    let gateway = ModelGateway::fixed(ResolvedModel {
        provider: "anthropic".into(),
        model: "mock".into(),
        prices,
        handle: model.clone().into(),
    });
    let pings = Arc::new(AtomicUsize::new(0));
    let agents = AgentService::new(
        redis.clone(),
        hub,
        publisher().await,
        config.clone(),
        gateway,
        SpendService::new(
            pg(&pool),
            config,
            ConfigUpdater::new(pg(&pool), redis.clone()),
            MembershipQueryService::new(read_only()),
        ),
        SkillService::new(pg(&pool)),
        MemoryService::new(read_only(), None),
        Arc::new(FakeHosts {
            pings: pings.clone(),
        }),
    );
    let resolver = PermissionResolver::new(read_only(), redis);
    let root = member(&pool, "root").await;
    make_root(&pool, root).await;
    Env {
        pool,
        agents,
        resolver,
        model,
        pings,
        root,
    }
}

impl Env {
    async fn budget(&self, member: MemberId, monthly_micro_usd: i64) {
        pg(&self.pool)
            .process(UpsertMemberBudget {
                member,
                monthly_micro_usd,
                at: datetime!(2026-01-01 00:00),
            })
            .await
            .unwrap();
    }

    async fn run(&self, prompt: &str) -> Result<RunId, Error> {
        let guard: UseGuard = prove::<_, UseRule>(
            Action::new(caller(self.root), Organization),
            &self.resolver,
            CheckOrder::Sequential,
        )
        .await
        .unwrap();
        self.agents
            .process(RunAgent {
                guard,
                profile: PROFILE,
                prompt: prompt.into(),
                model: None,
            })
            .await
    }

    async fn own(&self, member: MemberId) -> OwnRunGuard {
        prove::<_, IsSelf<PermissionResolver>>(
            Action::new(caller(member), MemberObject(member)),
            &self.resolver,
            CheckOrder::Sequential,
        )
        .await
        .unwrap()
    }

    /// Every chunk of `run`, from the start to its end.
    async fn chunks(&self, run: RunId) -> Vec<RunChunk> {
        let guard = self.own(self.root).await;
        let mut subscription = self
            .agents
            .process(SubscribeRun {
                guard,
                run,
                from: 0,
            })
            .await
            .unwrap();
        let mut chunks = Vec::new();
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(20), subscription.next())
            .await
            .expect("the run went quiet")
            .unwrap()
        {
            chunks.push(chunk);
        }
        chunks
    }
}

fn usage(input: u64, output: u64) -> Usage {
    let mut usage = Usage::default();
    usage.input_tokens = Some(input);
    usage.output_tokens = Some(output);
    usage
}

const CHEAP: Prices = Prices {
    input: 1_000_000,
    output: 1_000_000,
    cached_input: 0,
    cache_write: 0,
};

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_streams_text_then_completes(pool: PgPool) {
    let env = env(
        pool,
        vec![vec![
            MockStreamEvent::text("Hel"),
            MockStreamEvent::text("lo"),
            MockStreamEvent::final_response(usage(20, 5)),
        ]],
        CHEAP,
    )
    .await;
    env.budget(env.root, 1_000_000).await;
    let run = env.run("Say hello.").await.unwrap();
    assert_eq!(
        env.chunks(run).await,
        [
            RunChunk::Text("Hel".into()),
            RunChunk::Text("lo".into()),
            RunChunk::Completed {
                output: "Hello".into()
            },
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_is_refused_without_budget(pool: PgPool) {
    let env = env(
        pool,
        vec![vec![
            MockStreamEvent::text("Hello"),
            MockStreamEvent::final_response(usage(1, 1)),
        ]],
        CHEAP,
    )
    .await;
    // The default budget, 0, applies.
    assert!(matches!(
        env.run("Say hello.").await,
        Err(Error::BudgetExhausted)
    ));
    assert_eq!(env.model.request_count(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_stops_when_the_budget_runs_out(pool: PgPool) {
    let env = env(
        pool,
        vec![
            vec![
                MockStreamEvent::tool_call("t1", "run_script", json!({ "code": "1 + 1" })),
                MockStreamEvent::final_response(usage(1000, 0)),
            ],
            vec![
                MockStreamEvent::text("done"),
                MockStreamEvent::final_response(usage(1, 1)),
            ],
        ],
        // 1000 input tokens cost 1 USD.
        Prices {
            input: 1_000_000_000,
            ..CHEAP
        },
    )
    .await;
    env.budget(env.root, 500_000).await;
    let run = env.run("Count.").await.unwrap();
    let chunks = env.chunks(run).await;
    assert_eq!(
        chunks.last(),
        Some(&RunChunk::Failed(FailureReason::BudgetExhausted))
    );
    assert_eq!(env.model.request_count(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_script_call_reaches_the_host_object(pool: PgPool) {
    let env = env(
        pool,
        vec![
            vec![
                MockStreamEvent::tool_call("t1", "run_script", json!({ "code": "fake.ping()" })),
                MockStreamEvent::final_response(usage(10, 10)),
            ],
            vec![
                MockStreamEvent::text("pong"),
                MockStreamEvent::final_response(usage(10, 1)),
            ],
        ],
        CHEAP,
    )
    .await;
    env.budget(env.root, 1_000_000).await;
    let run = env.run("Ping.").await.unwrap();
    let chunks = env.chunks(run).await;
    let call = chunks
        .iter()
        .position(|chunk| matches!(chunk, RunChunk::ToolCall { name, .. } if name == "run_script"))
        .expect("a run_script call");
    let result = chunks
        .iter()
        .position(|chunk| matches!(chunk, RunChunk::ToolResult { .. }))
        .expect("its result");
    assert!(call < result);
    assert_eq!(
        chunks.last(),
        Some(&RunChunk::Completed {
            output: "pong".into()
        })
    );
    assert_eq!(env.pings.load(Ordering::SeqCst), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_member_cannot_subscribe(pool: PgPool) {
    let env = env(
        pool,
        vec![vec![
            MockStreamEvent::text("Hello"),
            MockStreamEvent::final_response(usage(1, 1)),
        ]],
        CHEAP,
    )
    .await;
    env.budget(env.root, 1_000_000).await;
    let run = env.run("Say hello.").await.unwrap();
    let other = member(&env.pool, "other").await;
    let guard = env.own(other).await;
    let subscribed = env
        .agents
        .process(SubscribeRun {
            guard,
            run,
            from: 0,
        })
        .await;
    assert!(matches!(
        subscribed,
        Err(Error::Internal(base::Error::NotFound))
    ));
}
