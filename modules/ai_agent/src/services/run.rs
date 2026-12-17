//! `AgentService`: runs an AI application's agent for a member, and lets
//! the member follow the run.
//!
//! A run is started on the server ([`RunAgent`]) and executes in the
//! process that started it, in a task of its own. Its output goes to a
//! Redis stream buffer ([`RUN_STREAM`]) as it happens, so the member can
//! follow it from any replica ([`SubscribeRun`]) and resume where it left
//! off. Each model call's usage is published as a [`UsageRecorded`]; the
//! run stops once it has spent the member's budget. A run is not resumed
//! after a restart: its followers fail once its buffer expires.

use crate::config::AgentConfig;
use crate::entities::redis::run::{FailureReason, RUN_OWNER, RUN_STREAM, RunChunk, RunOwner};
use crate::error::Error;
use crate::events::usage::{CallUsage, UsageRecorded};
use crate::services::gateway::{ModelGateway, ResolveModel, ResolvedModel};
use crate::services::memory::{MemoryService, Recall, Retain};
use crate::services::skill::{SkillIndex, SkillService};
use crate::services::spend::{Allowance, SpendService};
use crate::services::tools::{LoadSkillTool, RunScript, globals};
use crate::services::{OwnRunGuard, UseGuard, now};
use crate::utils::cost::{Prices, Tokens, cost_nano_usd, within_budget};
use crate::utils::period::hour_start_unix;
use crate::utils::preamble::{Preamble, Slot};
use ai_toolset::Toolsets;
use automation_script::api_index;
use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, LoadConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use redis::aio::ConnectionManager;
use rig::AgentBuilder;
use rig::agent::{MultiTurnStreamItem, StreamingResult};
use rig::completion::{PromptError, Usage};
use rig::error::ErrorKind;
use rig::streaming::{Item, StreamEvent};
use time::OffsetDateTime;
use tokio_stream::StreamExt;
use uuid::Uuid;
use wakuwaku::entity::ReadWrite;
use wakuwaku::entity::redis::dynamic::stream_buffer::StreamBufferSubscription;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::iggy::Publisher;

const MAX_PROMPT_CHARS: usize = 32_000;

/// A run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(pub Uuid);

impl RunId {
    fn key(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// What an AI application gives its agent.
#[derive(Debug, Clone, Copy)]
pub struct AgentProfile {
    /// The application, e.g. `torrent-assistant`; memories are kept under
    /// it.
    pub key: &'static str,
    /// The application's own instructions, after the operator's.
    pub instructions: &'static str,
    /// Give it the `run_script` tool over the modules' AI toolsets, as far
    /// as the caller may use them.
    pub scripting: bool,
    /// Give it the `load_skill` tool and the list of skills.
    pub skills: bool,
    /// Recall what it remembers about the member, and keep the exchange.
    pub memory: bool,
}

/// Runs agents and hands out their output.
#[derive(Clone)]
pub struct AgentService {
    redis: RedisDb<ReadWrite>,
    hub: WatchHub,
    publisher: Publisher,
    config: ConfigLoader,
    gateway: ModelGateway,
    spend: SpendService,
    skills: SkillService,
    memory: MemoryService,
    toolsets: Toolsets,
}

impl AgentService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        redis: RedisDb<ReadWrite>,
        hub: WatchHub,
        publisher: Publisher,
        config: ConfigLoader,
        gateway: ModelGateway,
        spend: SpendService,
        skills: SkillService,
        memory: MemoryService,
        toolsets: Toolsets,
    ) -> Self {
        Self {
            redis,
            hub,
            publisher,
            config,
            gateway,
            spend,
            skills,
            memory,
            toolsets,
        }
    }
}

/// Start `profile`'s agent on `prompt` for the guard's member, with
/// `model` or else the default model. The run goes on in the background;
/// follow it with [`SubscribeRun`].
///
/// `InvalidInput` for a service account or a prompt of 0 or over 32 000
/// characters, [`Error::NoModel`] without a usable model,
/// [`Error::Provider`] when it can't be connected to, and
/// [`Error::BudgetExhausted`] when the month's budget is spent.
pub struct RunAgent {
    pub guard: UseGuard,
    pub profile: AgentProfile,
    pub prompt: String,
    pub model: Option<Uuid>,
}

/// What a run needs once it started.
struct Run {
    id: RunId,
    member: MemberId,
    profile: AgentProfile,
    prompt: String,
    model: ResolvedModel,
    /// The month's spending when the run started, in nano-USD.
    spent_at_start: u64,
    budget_micro_usd: u64,
}

impl Processor<RunAgent> for AgentService {
    type Output = RunId;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: RunAgent) -> Result<RunId, Error> {
        let caller = input.guard.subject().caller.clone();
        let rebac::Subject::Member(member) = caller.subject() else {
            return Err(base::Error::InvalidInput.into());
        };
        let member = MemberId(member);
        let prompt_chars = input.prompt.chars().count();
        if input.prompt.trim().is_empty() || prompt_chars > MAX_PROMPT_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let config = self
            .config
            .process(LoadConfig::<AgentConfig>::new())
            .await?;
        let model = self
            .gateway
            .process(ResolveModel {
                model: input.model.or(config.default_model),
            })
            .await?;
        let allowance = self.spend.process(Allowance { member }).await?;
        if !within_budget(allowance.spent_nano_usd, allowance.budget_micro_usd) {
            return Err(Error::BudgetExhausted);
        }

        let profile = input.profile;
        let mut preamble = Preamble::default();
        preamble.set(Slot::Site, config.system_prompt.as_str());
        preamble.set(Slot::Application, profile.instructions);
        let hosts = if profile.scripting {
            globals(&self.toolsets, &caller).await.map_err(|error| {
                base::Error::Io(anyhow::anyhow!("the toolsets' permission gate: {error}"))
            })?
        } else {
            Vec::new()
        };
        if !hosts.is_empty() {
            preamble.set(
                Slot::Scripting,
                format!(
                    "Use the `run_script` tool to call these objects. A method takes one \
                     object (`args`) or nothing, is synchronous, and throws on failure. Only \
                     the names are listed here: evaluate `describe(\"<object>\")` or \
                     `describe(\"<object>.<method>\")` to read what a method does and the \
                     schema of its `args` before you rely on either.\n\n{}",
                    api_index(&hosts)
                ),
            );
        }
        if profile.skills {
            let index = self.skills.process(SkillIndex).await?;
            if !index.is_empty() {
                preamble.set(Slot::Skills, skills_text(&index));
            }
        }
        if profile.memory {
            match self
                .memory
                .process(Recall {
                    member,
                    query: input.prompt.clone(),
                })
                .await
            {
                Ok(memories) if !memories.is_empty() => {
                    preamble.set(Slot::Memory, memories_text(&memories));
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "recalling memories failed"),
            }
        }

        let id = RunId(Uuid::now_v7());
        self.redis
            .process(RUN_OWNER.put(
                id.key(),
                RunOwner {
                    member_id: member.0,
                },
            ))
            .await?;
        let mut builder = AgentBuilder::new(model.handle.clone())
            .preamble(preamble.render())
            .default_max_turns(usize::try_from(config.max_turns).unwrap_or(usize::MAX))
            .max_tokens(config.max_output_tokens.into());
        if !hosts.is_empty() {
            builder = builder.tool(RunScript::new(hosts));
        }
        if profile.skills {
            builder = builder.tool(LoadSkillTool::new(self.skills.clone()));
        }
        let stream = builder.build().prompt(input.prompt.as_str()).stream();
        let run = Run {
            id,
            member,
            profile,
            prompt: input.prompt,
            model,
            spent_at_start: allowance.spent_nano_usd,
            budget_micro_usd: allowance.budget_micro_usd,
        };
        tokio::spawn(self.clone().drive(run, stream));
        Ok(id)
    }
}

/// The skills part of the system prompt.
fn skills_text(index: &[(String, String)]) -> String {
    let mut text = "Skills you can load with the `load_skill` tool:".to_owned();
    for (name, description) in index {
        text.push_str(&format!("\n- {name}: {description}"));
    }
    text
}

/// The memory part of the system prompt.
fn memories_text(memories: &[String]) -> String {
    let mut text = "What you remember about this member:".to_owned();
    for memory in memories {
        text.push_str(&format!("\n- {memory}"));
    }
    text
}

/// The chunk an item of the agent's stream shows the member, if any. Model
/// calls and the final response are handled on their own.
pub fn chunk_of(item: &MultiTurnStreamItem) -> Option<RunChunk> {
    match item {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            text, ..
        })) => Some(RunChunk::Text(text.clone())),
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
            text,
            ..
        })) => Some(RunChunk::Reasoning(text.clone())),
        MultiTurnStreamItem::ToolCall { tool_call } => Some(RunChunk::ToolCall {
            call_id: tool_call.id.to_string(),
            name: tool_call.function.name.to_string(),
            arguments_json: serde_json::to_string(&tool_call.function.arguments)
                .unwrap_or_default(),
        }),
        MultiTurnStreamItem::ToolResult { tool_result } => Some(RunChunk::ToolResult {
            call_id: tool_result.call.to_string(),
        }),
        MultiTurnStreamItem::ModelTurnRetried { .. } => Some(RunChunk::TurnRetried),
        _ => None,
    }
}

/// The usage event of one model call of `member` at `now`, priced at
/// `prices`, as call `call_id`; `None` when the call counted nothing.
pub fn usage_event(
    usage: &Usage,
    prices: &Prices,
    member: MemberId,
    model: &ResolvedModel,
    now: OffsetDateTime,
    call_id: Uuid,
) -> Option<UsageRecorded> {
    let tokens = Tokens::from_usage(usage);
    if tokens.is_zero() {
        return None;
    }
    Some(UsageRecorded {
        member_id: member.0,
        hour_unix: hour_start_unix(now),
        provider: model.provider.clone(),
        model: model.model.clone(),
        calls: vec![CallUsage {
            call_id,
            input_tokens: tokens.input,
            cached_input_tokens: tokens.cached_input,
            cache_creation_input_tokens: tokens.cache_creation,
            output_tokens: tokens.output,
            reasoning_tokens: tokens.reasoning,
            cost_nano_usd: cost_nano_usd(&tokens, prices),
        }],
    })
}

/// Why a run failed, as its followers see it.
fn failure_of(error: &PromptError) -> FailureReason {
    match error {
        PromptError::MaxTurns { .. } => FailureReason::MaxTurns,
        PromptError::Provider(_) => FailureReason::Provider,
        PromptError::Report(report)
            if matches!(
                report.kind,
                ErrorKind::Http
                    | ErrorKind::Request
                    | ErrorKind::Response
                    | ErrorKind::Provider
                    | ErrorKind::ProviderResponse
                    | ErrorKind::Timeout
            ) =>
        {
            FailureReason::Provider
        }
        _ => FailureReason::Internal,
    }
}

impl AgentService {
    /// Append `chunk` to the run's buffer.
    async fn append(&self, run: RunId, chunk: RunChunk) -> Result<(), redis::RedisError> {
        self.redis
            .process(RUN_STREAM.append(run.key(), chunk))
            .await?;
        Ok(())
    }

    /// End the run's buffer with `chunk`.
    async fn end(&self, run: RunId, chunk: RunChunk) -> Result<(), redis::RedisError> {
        self.append(run, chunk).await?;
        self.redis.process(RUN_STREAM.finish(run.key())).await?;
        Ok(())
    }

    /// Follow the agent's stream to its end, writing it to the run's
    /// buffer. A Redis failure ends the run: its followers fail once the
    /// buffer expires.
    async fn drive(self, run: Run, stream: StreamingResult) {
        if let Err(error) = self.follow(&run, stream).await {
            tracing::error!(run = %run.id.0, %error, "a run's output could not be written");
        }
    }

    async fn follow(
        &self,
        run: &Run,
        mut stream: StreamingResult,
    ) -> Result<(), redis::RedisError> {
        let mut run_cost: u64 = 0;
        // Set once a model call spent the budget: the run ends unless the
        // call was its last.
        let mut exhausted = false;
        while let Some(item) = stream.next().await {
            let item = match item {
                Ok(item) => item,
                Err(error) => {
                    tracing::warn!(run = %run.id.0, %error, "a run failed");
                    return self.end(run.id, RunChunk::Failed(failure_of(&error))).await;
                }
            };
            if let MultiTurnStreamItem::FinalResponse(response) = &item {
                let output = response.output();
                self.end(
                    run.id,
                    RunChunk::Completed {
                        output: output.clone(),
                    },
                )
                .await?;
                self.remember(run, &output).await;
                return Ok(());
            }
            if exhausted {
                // Dropping the stream cancels the run.
                return self
                    .end(run.id, RunChunk::Failed(FailureReason::BudgetExhausted))
                    .await;
            }
            if let MultiTurnStreamItem::CompletionCall(call) = &item {
                let Some(event) = usage_event(
                    &call.usage,
                    &run.model.prices,
                    run.member,
                    &run.model,
                    now(),
                    Uuid::now_v7(),
                ) else {
                    continue;
                };
                let cost = event
                    .calls
                    .iter()
                    .map(|call| call.cost_nano_usd)
                    .sum::<u64>();
                run_cost = run_cost.saturating_add(cost);
                if let Err(error) = self.publisher.publish(event).await {
                    tracing::error!(run = %run.id.0, %error, "a model call's usage was not published");
                }
                exhausted = !within_budget(
                    run.spent_at_start.saturating_add(run_cost),
                    run.budget_micro_usd,
                );
                continue;
            }
            if let Some(chunk) = chunk_of(&item) {
                self.append(run.id, chunk).await?;
            }
        }
        // The stream ended without a final response or an error.
        self.end(run.id, RunChunk::Failed(FailureReason::Internal))
            .await
    }

    /// Keep the exchange in memory, when the profile wants it.
    async fn remember(&self, run: &Run, output: &str) {
        if !run.profile.memory {
            return;
        }
        let retained = self
            .memory
            .process(Retain {
                member: run.member,
                content: format!("User: {}\nAssistant: {output}", run.prompt),
                context: run.profile.key.to_owned(),
                document_id: run.id.0,
            })
            .await;
        if let Err(error) = retained {
            tracing::warn!(run = %run.id.0, %error, "keeping a run in memory failed");
        }
    }
}

/// Follow run `run` from chunk `from` on, for the guard's member.
/// `NotFound` for a run of another member, and once the run is an hour old.
pub struct SubscribeRun {
    pub guard: OwnRunGuard,
    pub run: RunId,
    pub from: u64,
}

/// A run's chunks, as they come.
pub struct RunSubscription {
    inner: StreamBufferSubscription<RunChunk, ConnectionManager>,
}

impl RunSubscription {
    /// The next chunk, waiting for it; `None` after the run's last one.
    pub async fn next(&mut self) -> Result<Option<RunChunk>, Error> {
        Ok(self.inner.recv().await?)
    }
}

impl Processor<SubscribeRun> for AgentService {
    type Output = RunSubscription;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: SubscribeRun) -> Result<RunSubscription, Error> {
        let member = input.guard.subject().object.0;
        let owner = self.redis.process(RUN_OWNER.get(input.run.key())).await?;
        if owner.is_none_or(|owner| owner.member_id != member.0) {
            return Err(base::Error::NotFound.into());
        }
        let inner = self
            .redis
            .process(RUN_STREAM.subscribe(input.run.key(), input.from, &self.hub))
            .await?;
        Ok(RunSubscription { inner })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig::test_utils::MockCompletionModel;
    use time::macros::datetime;

    fn model() -> ResolvedModel {
        ResolvedModel {
            provider: "anthropic".into(),
            model: "claude".into(),
            prices: Prices {
                input: 1_000_000,
                output: 2_000_000,
                cached_input: 0,
                cache_write: 0,
            },
            handle: MockCompletionModel::text("unused").into(),
        }
    }

    #[test]
    fn a_call_with_usage_becomes_one_priced_event() {
        let mut usage = Usage::default();
        usage.input_tokens = Some(20);
        usage.output_tokens = Some(5);
        let member = MemberId(Uuid::from_u128(9));
        let call = Uuid::from_u128(1);
        let resolved = model();
        let event = usage_event(
            &usage,
            &resolved.prices,
            member,
            &resolved,
            datetime!(2026-05-17 14:42 UTC),
            call,
        )
        .unwrap();
        assert_eq!(event.member_id, member.0);
        assert_eq!(
            event.hour_unix,
            datetime!(2026-05-17 14:00 UTC).unix_timestamp()
        );
        assert_eq!(
            (event.provider.as_str(), event.model.as_str()),
            ("anthropic", "claude")
        );
        assert_eq!(event.calls.len(), 1);
        assert_eq!(event.calls[0].call_id, call);
        assert_eq!(event.calls[0].input_tokens, 20);
        assert_eq!(event.calls[0].output_tokens, 5);
        // 20 at 1 USD and 5 at 2 USD per million: 30 micro-USD.
        assert_eq!(event.calls[0].cost_nano_usd, 30_000);
    }

    #[test]
    fn a_call_without_usage_publishes_nothing() {
        let resolved = model();
        assert!(
            usage_event(
                &Usage::default(),
                &resolved.prices,
                MemberId(Uuid::nil()),
                &resolved,
                OffsetDateTime::UNIX_EPOCH,
                Uuid::nil(),
            )
            .is_none()
        );
    }

    #[test]
    fn text_reasoning_and_retries_become_chunks() {
        use rig::streaming::Part;
        let text = MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            part: Part::new(0),
            text: "Hel".into(),
        }));
        assert_eq!(chunk_of(&text), Some(RunChunk::Text("Hel".into())));
        let reasoning =
            MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
                part: Part::new(0),
                text: "hmm".into(),
            }));
        assert_eq!(
            chunk_of(&reasoning),
            Some(RunChunk::Reasoning("hmm".into()))
        );
        assert_eq!(
            chunk_of(&MultiTurnStreamItem::ModelTurnRetried { turn: 1 }),
            Some(RunChunk::TurnRetried)
        );
    }

    #[test]
    fn provider_failures_are_told_apart() {
        assert_eq!(
            failure_of(&PromptError::MaxTurns {
                max_turns: 1,
                chat_history: Vec::new(),
                prompt: "hi".into(),
            }),
            FailureReason::MaxTurns
        );
    }
}
