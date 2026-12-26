//! Runs, end to end on a scripted model: their events, the budget that
//! stops them, the toolsets and host objects their scripts reach, and what
//! they leave to keep.

mod common;

use ai_agent::entities::db::budget::UpsertMemberBudget;
use ai_agent::error::Error;
use ai_agent::services::gateway::{ModelGateway, ResolvedModel};
use ai_agent::services::run::{
    AgentService, Complete, FailureReason, MeteredRun, RunEvent, StartRun,
};
use ai_agent::services::spend::SpendService;
use ai_agent::services::{UseGuard, UseRule};
use ai_agent::utils::cost::Prices;
use ai_toolset::{
    Approver, Effect, NoArgs, OnOrganization, OpCall, Operation, Operations, Proof, ToolError,
    ToolFuture, Toolbox, Toolsets, toolset,
};
use automation_script::{HostFuture, HostObject, MethodSpec};
use base::services::config::{ConfigLoader, ConfigUpdater};
use common::{caller, make_root, member, pg, publisher, redis, sync_permissions};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use rebac::{Action, Organization};
use rig::completion::{Message, Usage};
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use time::macros::datetime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};
use wakuwaku::proof::{CheckOrder, Predicate, ValidateContext, ValidateError, prove};

/// What the fake toolset's rule is proven in: nothing, as anyone may use it.
struct Open;

impl ValidateContext for Open {
    type IoError = ToolError;
}

struct Anyone;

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

/// A toolset counting its `ping`s.
struct Fake {
    pings: Arc<AtomicUsize>,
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
        Operations::new().with::<Ping>()
    }
}

struct Ping;

impl Operation<Fake> for Ping {
    const NAME: &'static str = "ping";
    const DESCRIPTION: &'static str = "Count a ping.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = String;
    type Scope = OnOrganization;
    type Rule = Anyone;

    async fn run(fake: &Fake, _: Proof<Fake, Self>, _: NoArgs) -> Result<String, ToolError> {
        fake.pings.fetch_add(1, Ordering::SeqCst);
        Ok("pong".to_owned())
    }
}

/// Admits every call.
struct AdmitAll;

impl Approver for AdmitAll {
    fn approve<'a>(&'a self, _: OpCall<'a>) -> ToolFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

/// An application's own script global.
struct Echo;

impl HostObject for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn description(&self) -> &'static str {
        "Echoes."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![MethodSpec {
            name: "say",
            description: "Answer the argument.",
            input: None,
            output: None,
        }]
    }

    fn call<'a>(&'a self, _: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move { Ok(args.into_iter().next().unwrap_or(Value::Null)) })
    }
}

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
        publisher().await,
        config.clone(),
        gateway,
        SpendService::new(
            pg(&pool),
            config,
            ConfigUpdater::new(pg(&pool), redis.clone()),
            MembershipQueryService::new(read_only()),
        ),
        Toolsets::new(vec![toolset(Fake {
            pings: pings.clone(),
            open: Open,
        })]),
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

    /// Start a run on `prompt` with the `fake` toolset.
    async fn run(&self, prompt: &str) -> Result<MeteredRun, Error> {
        self.start(prompt, vec!["fake".into()], vec![]).await
    }

    async fn start(
        &self,
        prompt: &str,
        toolsets: Vec<String>,
        hosts: Vec<Arc<dyn HostObject>>,
    ) -> Result<MeteredRun, Error> {
        let guard: UseGuard = prove::<_, UseRule>(
            Action::new(caller(self.root), Organization),
            &self.resolver,
            CheckOrder::Sequential,
        )
        .await
        .unwrap();
        self.agents
            .process(StartRun {
                guard,
                model: None,
                reasoning: None,
                instructions: "You are a test.".into(),
                context: String::new(),
                history: vec![],
                prompt: Message::user(prompt),
                toolsets,
                approver: Arc::new(AdmitAll),
                hosts,
                files: None,
                namespaces: vec![],
            })
            .await
    }
}

/// Every event of `run`, to its end.
async fn events(mut run: MeteredRun) -> Vec<RunEvent> {
    let mut events = Vec::new();
    while let Some(event) = tokio::time::timeout(Duration::from_secs(20), run.next())
        .await
        .expect("the run went quiet")
    {
        events.push(event);
    }
    events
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
async fn a_run_streams_text_then_finishes(pool: PgPool) {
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
    let events = events(env.run("Say hello.").await.unwrap()).await;
    let texts: Vec<&RunEvent> = events
        .iter()
        .filter(|event| matches!(event, RunEvent::Text(_)))
        .collect();
    assert_eq!(
        texts,
        [&RunEvent::Text("Hel".into()), &RunEvent::Text("lo".into())]
    );
    assert!(events.contains(&RunEvent::Usage {
        input_tokens: 20,
        output_tokens: 5
    }));
    let Some(RunEvent::Finished { output, messages }) = events.last() else {
        unreachable!("the run finishes: {events:?}");
    };
    assert_eq!(output, "Hello");
    // What the run added starts after the prompt.
    assert!(matches!(messages.first(), Some(Message::Assistant(_))));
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
    let events = events(env.run("Count.").await.unwrap()).await;
    assert_eq!(
        events.last(),
        Some(&RunEvent::Failed {
            reason: FailureReason::BudgetExhausted,
        })
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, RunEvent::Committed(_))),
        "the batch never ran: {events:?}"
    );
    assert_eq!(env.model.request_count(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_script_call_reaches_the_host_object(pool: PgPool) {
    let env = env(
        pool,
        vec![
            vec![
                MockStreamEvent::tool_call(
                    "t1",
                    "run_script",
                    json!({ "code": "await fake.ping()" }),
                ),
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
    let events = events(env.run("Ping.").await.unwrap()).await;
    let call = events
        .iter()
        .position(|event| matches!(event, RunEvent::ToolCall { name, .. } if name == "run_script"))
        .expect("a run_script call");
    let result = events
        .iter()
        .position(|event| {
            matches!(
                event,
                RunEvent::ToolResult {
                    is_error: false,
                    ..
                }
            )
        })
        .expect("its result");
    assert!(call < result);
    // The batch is handed out as it settles, right after its result.
    let Some(RunEvent::Committed(batch)) = events.get(result + 1) else {
        unreachable!("the batch is committed after its result: {events:?}");
    };
    match batch.as_slice() {
        [Message::Assistant(turn), Message::User { content }] => {
            assert_eq!(turn.tool_calls().count(), 1);
            assert!(content.iter().all(|part| part.as_tool_result().is_some()));
        }
        other => panic!("unexpected batch: {other:?}"),
    }
    // What follows the batch is all `Finished` carries.
    let Some(RunEvent::Finished { output, messages }) = events.last() else {
        unreachable!("the run finishes: {events:?}");
    };
    assert_eq!(output, "pong");
    assert!(matches!(
        messages.as_slice(),
        [Message::Assistant(turn)] if turn.text() == "pong"
    ));
    assert_eq!(env.pings.load(Ordering::SeqCst), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_toolset_left_out_is_not_reached(pool: PgPool) {
    let env = env(
        pool,
        vec![
            vec![
                MockStreamEvent::tool_call(
                    "t1",
                    "run_script",
                    json!({ "code": "await echo.say(1); await fake.ping()" }),
                ),
                MockStreamEvent::final_response(usage(10, 10)),
            ],
            vec![
                MockStreamEvent::text("no fake"),
                MockStreamEvent::final_response(usage(10, 1)),
            ],
        ],
        CHEAP,
    )
    .await;
    env.budget(env.root, 1_000_000).await;
    let run = env
        .start("Ping.", vec![], vec![Arc::new(Echo)])
        .await
        .unwrap();
    let events = events(run).await;
    assert!(
        events
            .iter()
            .any(|event| matches!(event, RunEvent::ToolResult { is_error: true, .. })),
        "the script throws: {events:?}"
    );
    assert_eq!(env.pings.load(Ordering::SeqCst), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_out_of_turns_keeps_what_it_did(pool: PgPool) {
    // More turns than the default `max_turns` (8), each calling the tool.
    let turns = (0..9)
        .map(|turn| {
            vec![
                MockStreamEvent::tool_call(
                    format!("t{turn}"),
                    "run_script",
                    json!({ "code": "1 + 1" }),
                ),
                MockStreamEvent::final_response(usage(1, 1)),
            ]
        })
        .collect();
    let env = env(pool, turns, CHEAP).await;
    env.budget(env.root, 1_000_000).await;
    let events = events(env.run("Loop.").await.unwrap()).await;
    assert_eq!(
        events.last(),
        Some(&RunEvent::Failed {
            reason: FailureReason::MaxTurns,
        })
    );
    // Every batch is kept, the last one's too, whose results the run never
    // reported before it ran out of turns.
    let committed: Vec<&Message> = events
        .iter()
        .filter_map(|event| match event {
            RunEvent::Committed(messages) => Some(messages),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(committed.len(), 16);
    assert!(matches!(committed.last(), Some(Message::User { .. })));
}

#[sqlx::test(migrations = "../../migrations")]
async fn complete_answers_the_model_text(pool: PgPool) {
    let env = env(
        pool,
        vec![vec![
            MockStreamEvent::text("A summary."),
            MockStreamEvent::final_response(usage(30, 4)),
        ]],
        CHEAP,
    )
    .await;
    env.budget(env.root, 1_000_000).await;
    let answer = env
        .agents
        .process(Complete {
            member: env.root,
            model: None,
            reasoning: None,
            instructions: "Summarize.".into(),
            prompt: "Some text.".into(),
        })
        .await
        .unwrap();
    assert_eq!(answer.text, "A summary.");
    assert_eq!(answer.tokens, 34);
    assert_eq!(env.model.request_count(), 1);
}
