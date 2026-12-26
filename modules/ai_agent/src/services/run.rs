//! `AgentService`: runs an AI application's agent for a member.
//!
//! An application starts a run with [`StartRun`] and drives the
//! [`MeteredRun`] it gets back: the run makes progress only as the
//! application asks for its next [`RunEvent`], and its transcript is the
//! application's to keep, one settled tool batch at a time. Each model
//! call's usage is published as a [`UsageRecorded`]; the run fails once it
//! has spent the member's budget.
//! [`Complete`] is one model call without tools on the same terms.

use crate::config::AgentConfig;
use crate::error::{Error, provider_failure};
use crate::events::usage::{CallUsage, UsageRecorded};
use crate::services::gateway::{
    EnabledModel, EnabledModels, ModelGateway, ResolveModel, ResolvedModel,
};
use crate::services::spend::{Allowance, AllowanceView, SpendService};
use crate::services::tools::{RunScript, globals};
use crate::services::{UseGuard, now};
use crate::utils::batch::Batches;
use crate::utils::cost::{Prices, Tokens, cost_nano_usd, within_budget};
use crate::utils::period::hour_start_unix;
use crate::utils::preamble::{Preamble, Slot};
use ai_toolset::{Approver, Toolsets};
use automation_script::{FileSystem, Globals, HostObject, Namespace, api_index};
use base::events::Publisher;
use base::services::config::{ConfigLoader, LoadConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use rig::AgentBuilder;
use rig::agent::{MultiTurnStreamItem, StreamingResult};
use rig::completion::message::ToolResult;
use rig::completion::{FinishReason, Message, PromptError, Usage};
use rig::error::ErrorKind;
use rig::streaming::{Item, StreamEvent};
use std::sync::Arc;
use time::OffsetDateTime;
use tokio_stream::StreamExt;
use tracing::{Instrument, Span};
use uuid::Uuid;

/// Runs agents and meters them.
#[derive(Clone)]
pub struct AgentService {
    publisher: Publisher,
    config: ConfigLoader,
    gateway: ModelGateway,
    spend: SpendService,
    toolsets: Toolsets,
}

impl AgentService {
    pub const fn new(
        publisher: Publisher,
        config: ConfigLoader,
        gateway: ModelGateway,
        spend: SpendService,
        toolsets: Toolsets,
    ) -> Self {
        Self {
            publisher,
            config,
            gateway,
            spend,
            toolsets,
        }
    }
}

/// Start an agent for the guard's member, with `model` or else the default
/// model. The caller drives the returned run.
///
/// `InvalidInput` for a service account, [`Error::NoModel`] without a
/// usable model, [`Error::Provider`] when it can't be connected to, and
/// [`Error::BudgetExhausted`] when the month's budget is spent.
pub struct StartRun {
    pub guard: UseGuard,
    pub model: Option<Uuid>,
    /// The thinking level, by rig's name; `None`, or one the model does not
    /// take: the model's own.
    pub reasoning: Option<String>,
    pub instructions: String,
    /// What the application adds after the scripting reference.
    pub context: String,
    pub history: Vec<Message>,
    pub prompt: Message,
    /// Namespaces of the toolsets the run's scripts may use.
    pub toolsets: Vec<String>,
    /// Asked before each toolset operation of the run, once its rule is
    /// proven; it must refuse a `Destroy` the member has not approved.
    pub approver: Arc<dyn Approver>,
    /// The application's own script globals, after the toolsets.
    pub hosts: Vec<Arc<dyn HostObject>>,
    /// The files the run's scripts reach as VFDs, and hand to tools.
    pub files: Option<Arc<dyn FileSystem>>,
    /// The classes and functions the run's scripts compute with.
    pub namespaces: Vec<Arc<Namespace>>,
}

/// Why a run ended without an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureReason {
    /// The member's monthly budget is used up.
    BudgetExhausted,
    /// The AI provider failed.
    Provider,
    /// The agent took more model calls than `max_turns`.
    MaxTurns,
    Internal,
}

impl FailureReason {
    const fn as_str(self) -> &'static str {
        match self {
            Self::BudgetExhausted => "budget_exhausted",
            Self::Provider => "provider",
            Self::MaxTurns => "max_turns",
            Self::Internal => "internal",
        }
    }
}

/// What a run did, as it happens. A run ends with exactly one
/// [`Finished`](Self::Finished) or [`Failed`](Self::Failed).
///
/// The run's transcript is handed out in order: each settled tool batch as
/// [`Committed`](Self::Committed), then what follows the last one in
/// `Finished`. A run dropped or failed in the middle of a batch hands out
/// nothing of that batch.
#[derive(Debug, Clone, PartialEq)]
pub enum RunEvent {
    /// More of the answer.
    Text(String),
    /// More of the model's reasoning.
    Reasoning(String),
    /// The agent called a tool.
    ToolCall {
        call_id: String,
        name: String,
        arguments: serde_json::Value,
    },
    /// The tool call `call_id` answered.
    ToolResult {
        call_id: String,
        output: String,
        is_error: bool,
    },
    /// The text since the last tool result was discarded; the model tries
    /// the turn again.
    TurnRetried,
    /// One model call finished: every token it read and wrote.
    Usage {
        input_tokens: u64,
        output_tokens: u64,
    },
    /// Tool batches settled: the assistant message calling the tools, then
    /// the message with their results, for each. The text and reasoning
    /// streamed since the last commit are in it.
    Committed(Vec<Message>),
    /// Terminal. `messages`: what the run added after the last
    /// [`Committed`](Self::Committed) (after the prompt without one).
    Finished {
        output: String,
        messages: Vec<Message>,
    },
    /// Terminal. A run out of turns commits its last batch before.
    Failed { reason: FailureReason },
}

/// A run in progress, metered against its member's budget. It makes
/// progress only while [`next`](Self::next) is awaited; dropping it
/// cancels the run.
///
/// The run has a span of its own, `LLM:Run`, a child of the span it was
/// started in; its model calls (`LLM:Completion`) and scripts are inside.
pub struct MeteredRun {
    stream: StreamingResult,
    publisher: Publisher,
    member: MemberId,
    model: ResolvedModel,
    /// The month's spending when the run started, in nano-USD.
    spent_at_start: u64,
    budget_micro_usd: u64,
    /// What the run's model calls cost so far, in nano-USD.
    run_cost: u64,
    /// Set once a model call spent the budget: the run ends unless the
    /// call was its last.
    exhausted: bool,
    /// How many messages of history preceded the prompt.
    history_len: usize,
    /// The stream folded into the tool batches it settles.
    batches: Batches,
    /// How many messages [`RunEvent::Committed`] handed out.
    committed: usize,
    /// The event handed out before the run goes on.
    queued: Option<RunEvent>,
    /// Set after the terminal event.
    done: bool,
    /// `LLM:Run`.
    span: Span,
    /// `LLM:Completion` of the model call in progress.
    call: Span,
    /// The next poll of the stream calls the model.
    calls_next: bool,
}

impl MeteredRun {
    /// The run's next event; `None` after its terminal one.
    pub async fn next(&mut self) -> Option<RunEvent> {
        if self.done {
            return None;
        }
        let event = match self.queued.take() {
            Some(event) => event,
            None => self.advance().await,
        };
        let outcome = match &event {
            RunEvent::Finished { .. } => Some("finished"),
            RunEvent::Failed { reason } => Some(reason.as_str()),
            _ => None,
        };
        if let Some(outcome) = outcome {
            self.done = true;
            self.call = Span::none();
            self.span.record("outcome", outcome);
        }
        Some(event)
    }

    async fn advance(&mut self) -> RunEvent {
        loop {
            if std::mem::take(&mut self.calls_next) {
                self.call = self.completion_span();
            }
            let Some(item) = self.stream.next().await else {
                break;
            };
            let item = match item {
                Ok(item) => item,
                Err(PromptError::MaxTurns { chat_history, .. }) => {
                    // The last batch settled, but the run ran out of turns
                    // before it reported its results.
                    let rest: Vec<Message> = chat_history
                        .into_iter()
                        .skip(
                            self.history_len
                                .saturating_add(1)
                                .saturating_add(self.committed),
                        )
                        .collect();
                    let failed = RunEvent::Failed {
                        reason: FailureReason::MaxTurns,
                    };
                    if rest.is_empty() {
                        return failed;
                    }
                    self.queued = Some(failed);
                    return self.commit(rest);
                }
                Err(error) => {
                    let failure = failure_text(&error);
                    self.call.record("error", failure.as_str());
                    self.span
                        .in_scope(|| tracing::warn!(error = failure, "a run failed"));
                    return RunEvent::Failed {
                        reason: failure_of(&error),
                    };
                }
            };
            if let MultiTurnStreamItem::FinalResponse(response) = item {
                return RunEvent::Finished {
                    output: response.output(),
                    messages: response
                        .messages
                        .into_iter()
                        .skip(self.committed.saturating_add(1))
                        .collect(),
                };
            }
            if self.exhausted {
                return RunEvent::Failed {
                    reason: FailureReason::BudgetExhausted,
                };
            }
            if let MultiTurnStreamItem::CompletionCall(call) = &item {
                self.end_call(&call.usage, call.finish_reason.as_ref());
                let span = self.span.clone();
                if let Some(event) = self.meter(&call.usage).instrument(span).await {
                    return event;
                }
                continue;
            }
            let settled = self.batches.fold(&item);
            self.calls_next =
                settled.is_some() || matches!(item, MultiTurnStreamItem::ModelTurnRetried { .. });
            let event = event_of(item);
            if let Some(messages) = settled {
                let committed = self.commit(messages.into());
                return match event {
                    Some(event) => {
                        self.queued = Some(committed);
                        event
                    }
                    None => committed,
                };
            }
            if let Some(event) = event {
                return event;
            }
        }
        // The stream ended without a final response or an error.
        RunEvent::Failed {
            reason: FailureReason::Internal,
        }
    }

    /// `messages` handed out as [`RunEvent::Committed`].
    fn commit(&mut self, messages: Vec<Message>) -> RunEvent {
        self.committed = self.committed.saturating_add(messages.len());
        RunEvent::Committed(messages)
    }

    /// The span of a model call that starts now.
    fn completion_span(&self) -> Span {
        tracing::info_span!(
            parent: &self.span,
            "LLM:Completion",
            gen_ai.provider.name = %self.model.provider,
            gen_ai.request.model = %self.model.model,
            gen_ai.usage.input_tokens = tracing::field::Empty,
            gen_ai.usage.output_tokens = tracing::field::Empty,
            gen_ai.response.finish_reasons = tracing::field::Empty,
            error = tracing::field::Empty,
        )
    }

    /// End the span of the model call that counted `usage`.
    fn end_call(&mut self, usage: &Usage, finish: Option<&FinishReason>) {
        let call = std::mem::replace(&mut self.call, Span::none());
        let tokens = Tokens::from_usage(usage);
        call.record("gen_ai.usage.input_tokens", tokens.all_input());
        call.record("gen_ai.usage.output_tokens", tokens.output);
        if let Some(finish) = finish {
            call.record(
                "gen_ai.response.finish_reasons",
                tracing::field::debug(finish),
            );
        }
    }

    /// Count one model call: publish its usage, add its cost, and note
    /// whether the budget is spent. `None` when it counted nothing.
    async fn meter(&mut self, usage: &Usage) -> Option<RunEvent> {
        let event = usage_event(
            usage,
            &self.model.prices,
            self.member,
            &self.model,
            now(),
            Uuid::now_v7(),
        )?;
        let cost = event
            .calls
            .iter()
            .map(|call| call.cost_nano_usd)
            .sum::<u64>();
        self.run_cost = self.run_cost.saturating_add(cost);
        if let Err(error) = self.publisher.publish(event).await {
            tracing::error!(%error, "a model call's usage was not published");
        }
        self.exhausted = !within_budget(
            self.spent_at_start.saturating_add(self.run_cost),
            self.budget_micro_usd,
        );
        let tokens = Tokens::from_usage(usage);
        Some(RunEvent::Usage {
            input_tokens: tokens.all_input(),
            output_tokens: tokens.output,
        })
    }
}

/// The event an item of the agent's stream shows, if any. Model calls and
/// the final response are handled on their own.
fn event_of(item: MultiTurnStreamItem) -> Option<RunEvent> {
    match item {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            text, ..
        })) => Some(RunEvent::Text(text)),
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
            text,
            ..
        })) => Some(RunEvent::Reasoning(text)),
        MultiTurnStreamItem::ToolCall { tool_call } => Some(RunEvent::ToolCall {
            call_id: tool_call.id.to_string(),
            name: tool_call.function.name.to_string(),
            arguments: serde_json::Value::Object(tool_call.function.arguments),
        }),
        MultiTurnStreamItem::ToolResult { tool_result } => Some(RunEvent::ToolResult {
            call_id: tool_result.call.to_string(),
            output: tool_output(&tool_result),
            is_error: tool_result.is_error,
        }),
        MultiTurnStreamItem::ModelTurnRetried { .. } => Some(RunEvent::TurnRetried),
        _ => None,
    }
}

/// A tool result's parts as text: text as it is, JSON as its compact text,
/// a picture as `[picture]`, one part per line.
fn tool_output(result: &ToolResult) -> String {
    result
        .content
        .iter()
        .map(|part| part.to_text("[picture]"))
        .collect::<Vec<_>>()
        .join("\n")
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
            cached_input_tokens: tokens.cached_input,
            cache_write_tokens: tokens.cache_write,
            input_tokens: tokens.input,
            output_tokens: tokens.output,
            cost_nano_usd: cost_nano_usd(&tokens, prices),
        }],
    })
}

/// Why a run failed.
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

/// What is logged of `error`: never what the member or the model wrote.
fn failure_text(error: &PromptError) -> String {
    match error {
        PromptError::Provider(error) => provider_failure(&error.report()),
        PromptError::Report(report) => provider_failure(report),
        PromptError::UnknownToolCall { .. } => "the model called an unknown tool".to_owned(),
        _ => "the agent stopped".to_owned(),
    }
}

/// The span of a run of `member` on `model`.
fn run_span(member: MemberId, model: &ResolvedModel) -> Span {
    tracing::info_span!(
        "LLM:Run",
        identity = %rebac::Subject::Member(member.0),
        gen_ai.provider.name = %model.provider,
        gen_ai.request.model = %model.model,
        outcome = tracing::field::Empty,
    )
}

/// What a run of `member` may spend, on which model.
struct Metering {
    config: AgentConfig,
    model: ResolvedModel,
    allowance: AllowanceView,
}

impl AgentService {
    /// The configuration, `model` (or the default) connected, and
    /// `member`'s allowance; [`Error::BudgetExhausted`] when it is spent.
    async fn metering(&self, member: MemberId, model: Option<Uuid>) -> Result<Metering, Error> {
        let config = self
            .config
            .process(LoadConfig::<AgentConfig>::new())
            .await?;
        let model = self
            .gateway
            .process(ResolveModel {
                model: model.or(config.default_model),
            })
            .await?;
        let allowance = self.spend.process(Allowance { member }).await?;
        if !within_budget(allowance.spent_nano_usd, allowance.budget_micro_usd) {
            return Err(Error::BudgetExhausted);
        }
        Ok(Metering {
            config,
            model,
            allowance,
        })
    }

    /// `stream` of `member`, running in `span`, metered as `metering` says.
    fn metered(
        &self,
        member: MemberId,
        metering: Metering,
        history_len: usize,
        stream: StreamingResult,
        span: Span,
    ) -> MeteredRun {
        MeteredRun {
            stream,
            publisher: self.publisher.clone(),
            member,
            model: metering.model,
            spent_at_start: metering.allowance.spent_nano_usd,
            budget_micro_usd: metering.allowance.budget_micro_usd,
            run_cost: 0,
            exhausted: false,
            history_len,
            batches: Batches::default(),
            committed: 0,
            queued: None,
            done: false,
            span,
            call: Span::none(),
            calls_next: true,
        }
    }
}

/// The member a guard is for; `InvalidInput` for a service account.
fn member_of(guard: &UseGuard) -> Result<MemberId, Error> {
    match guard.subject().caller.subject() {
        rebac::Subject::Member(member) => Ok(MemberId(member)),
        _ => Err(base::Error::InvalidInput.into()),
    }
}

impl Processor<StartRun> for AgentService {
    type Output = MeteredRun;
    type Error = Error;

    #[tracing::instrument(name = "Service:StartRun", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: StartRun) -> Result<MeteredRun, Error> {
        let member = member_of(&input.guard)?;
        let caller = input.guard.subject().caller.clone();
        let metering = self.metering(member, input.model).await?;

        let mut hosts = globals(&self.toolsets, &caller, &input.toolsets, input.approver)
            .await
            .map_err(|error| {
                base::Error::Io(anyhow::anyhow!("the toolsets' permission gate: {error}"))
            })?;
        hosts.extend(input.hosts);
        let globals = Globals {
            hosts,
            files: input.files,
            namespaces: input.namespaces,
            pictures: metering.model.reads_pictures(),
        };

        let mut preamble = Preamble::default();
        preamble.set(Slot::Site, metering.config.system_prompt.as_str());
        preamble.set(Slot::Application, input.instructions);
        if !globals.is_empty() {
            preamble.set(
                Slot::Scripting,
                format!(
                    "Use the `run_script` tool to call these objects and classes, declared in \
                     TypeScript. Methods that return a Promise must be awaited, and a failure \
                     rejects it; where a method takes a FileVFD or a DirectoryVFD, give it the \
                     VFD itself. `integer` is a number \
                     without a fraction. Pass each value you need to read to \
                     `print(name, value)`. What a method does and the types it names are not \
                     shown here: evaluate `describe(\"<name>\")` or \
                     `describe(\"<name>.<method>\")` to read them before you rely on either. It \
                     declares one level of types; `describe(\"<name>.<method>\", 2)` also \
                     declares the types those name, and so on.\n\n{}",
                    api_index(&globals)
                ),
            );
        }
        preamble.set(Slot::Context, input.context);

        let mut builder = AgentBuilder::new(metering.model.handle.clone())
            .preamble(preamble.render())
            .default_max_turns(usize::try_from(metering.config.max_turns).unwrap_or(usize::MAX))
            .max_tokens(metering.config.max_output_tokens.into());
        if let Some(reasoning) = input
            .reasoning
            .as_deref()
            .and_then(|level| metering.model.reasoning(level))
        {
            builder = builder.reasoning(reasoning);
        }
        if !globals.is_empty() {
            builder = builder.tool(RunScript::new(globals));
        }
        let history_len = input.history.len();
        let span = run_span(member, &metering.model);
        // The stream runs in the span it is built in.
        let stream = span.in_scope(|| {
            builder
                .build()
                .prompt(input.prompt)
                .history(input.history)
                .stream()
        });
        Ok(self.metered(member, metering, history_len, stream, span))
    }
}

/// The models the guard's member may pick, and the default one.
pub struct UsableModels {
    pub guard: UseGuard,
}

/// What [`UsableModels`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsableModelsView {
    /// By display name.
    pub models: Vec<EnabledModel>,
    pub default_model: Option<Uuid>,
}

impl Processor<UsableModels> for AgentService {
    type Output = UsableModelsView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UsableModels", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UsableModels) -> Result<UsableModelsView, Error> {
        let config = self
            .config
            .process(LoadConfig::<AgentConfig>::new())
            .await?;
        Ok(UsableModelsView {
            models: self.gateway.process(EnabledModels).await?,
            default_model: config.default_model,
        })
    }
}

/// One model call without tools for `member`, on their budget. Unguarded:
/// for AI applications' services, on behalf of a member they already
/// checked.
pub struct Complete {
    pub member: MemberId,
    pub model: Option<Uuid>,
    /// The thinking level, as [`StartRun::reasoning`].
    pub reasoning: Option<String>,
    /// The whole system prompt; the operator's is left out.
    pub instructions: String,
    pub prompt: String,
}

/// What [`Complete`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub text: String,
    /// Every token the model call read and wrote.
    pub tokens: u64,
}

impl Processor<Complete> for AgentService {
    type Output = Completion;
    type Error = Error;

    #[tracing::instrument(name = "Service:Complete", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Complete) -> Result<Completion, Error> {
        let metering = self.metering(input.member, input.model).await?;
        let mut builder = AgentBuilder::new(metering.model.handle.clone())
            .preamble(input.instructions)
            .default_max_turns(1)
            .max_tokens(metering.config.max_output_tokens.into());
        if let Some(reasoning) = input
            .reasoning
            .as_deref()
            .and_then(|level| metering.model.reasoning(level))
        {
            builder = builder.reasoning(reasoning);
        }
        let span = run_span(input.member, &metering.model);
        let stream = span.in_scope(|| builder.build().prompt(Message::user(input.prompt)).stream());
        let mut run = self.metered(input.member, metering, 0, stream, span);
        let mut tokens = 0_u64;
        while let Some(event) = run.next().await {
            match event {
                RunEvent::Usage {
                    input_tokens,
                    output_tokens,
                } => {
                    tokens = tokens
                        .saturating_add(input_tokens)
                        .saturating_add(output_tokens);
                }
                RunEvent::Finished { output, .. } => {
                    return Ok(Completion {
                        text: output,
                        tokens,
                    });
                }
                RunEvent::Failed { reason, .. } => {
                    return Err(match reason {
                        FailureReason::BudgetExhausted => Error::BudgetExhausted,
                        FailureReason::Provider => Error::Provider("the model call failed".into()),
                        other => base::Error::Io(anyhow::anyhow!("a model call failed: {other:?}"))
                            .into(),
                    });
                }
                _ => {}
            }
        }
        Err(base::Error::Io(anyhow::anyhow!("a model call ended without an answer")).into())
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
    fn text_reasoning_and_retries_become_events() {
        use rig::streaming::Part;
        let text = MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            part: Part::new(0),
            text: "Hel".into(),
        }));
        assert_eq!(event_of(text), Some(RunEvent::Text("Hel".into())));
        let reasoning =
            MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
                part: Part::new(0),
                text: "hmm".into(),
            }));
        assert_eq!(event_of(reasoning), Some(RunEvent::Reasoning("hmm".into())));
        assert_eq!(
            event_of(MultiTurnStreamItem::ModelTurnRetried { turn: 1 }),
            Some(RunEvent::TurnRetried)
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
