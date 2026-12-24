/**
 * What the pages show of sessions, messages and approvals: plain objects the
 * remote functions return and the chat updates as a turn streams.
 */
import { m } from '#lib/paraglide/messages.js';

/** Why a turn failed (`TurnFailure`, without its prefix, in lower case). */
export type FailureReason = 'budget_exhausted' | 'no_model' | 'provider' | 'max_turns' | 'internal';

const REASONS: readonly FailureReason[] = ['budget_exhausted', 'no_model', 'provider', 'max_turns', 'internal'];

/** A `TurnFailure` as its JSON name (`TURN_FAILURE_PROVIDER`); an unknown one is internal. */
export function failureOf(name: string): FailureReason {
	const reason = name.replace(/^TURN_FAILURE_/, '').toLowerCase();
	return REASONS.find((known) => known === reason) ?? 'internal';
}

/** The sentence a failed turn's notice shows. */
export function failureMessage(reason: FailureReason): string {
	switch (reason) {
		case 'budget_exhausted':
			return m.failure_budget_exhausted();
		case 'no_model':
			return m.failure_no_model();
		case 'provider':
			return m.failure_provider();
		case 'max_turns':
			return m.failure_max_turns();
		case 'internal':
			return m.failure_internal();
	}
}

/** A thinking level, by rig's name. */
export type ReasoningLevel = 'off' | 'minimal' | 'low' | 'medium' | 'high' | 'xhigh' | 'max';

const LEVELS: readonly ReasoningLevel[] = ['off', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max'];

/** The level rig names `name`; `null` for none or one this app does not know. */
export function reasoningOf(name: string | undefined): ReasoningLevel | null {
	return LEVELS.find((level) => level === name) ?? null;
}

/** The level's name as the member reads it. */
export function reasoningLabel(level: ReasoningLevel): string {
	switch (level) {
		case 'off':
			return m.reasoning_off();
		case 'minimal':
			return m.reasoning_minimal();
		case 'low':
			return m.reasoning_low();
		case 'medium':
			return m.reasoning_medium();
		case 'high':
			return m.reasoning_high();
		case 'xhigh':
			return m.reasoning_xhigh();
		case 'max':
			return m.reasoning_max();
	}
}

/** A model a session may run on. */
export interface ModelChoice {
	id: string;
	name: string;
	/** The thinking levels it takes, least first; empty: only its own. */
	levels: ReasoningLevel[];
	/** The level it uses when none is set, if known. */
	defaultLevel: ReasoningLevel | null;
}

/** `level` when `model` takes it, else `null` (the model's own). */
export function levelFor(model: ModelChoice | undefined, level: ReasoningLevel | null): ReasoningLevel | null {
	return level !== null && model?.levels.includes(level) ? level : null;
}

/** A session as the sidebar and the chat's header show it. */
export interface SessionView {
	id: string;
	/** Empty until the first message names it. */
	title: string;
	/** `null`: the default model. */
	modelId: string | null;
	/** `null`: the model's own. */
	reasoning: ReasoningLevel | null;
	toolsets: string[];
	internet: boolean;
	/** Tokens all its model calls read and wrote. */
	totalTokens: number;
	/** The last message summarized; 0: nothing summarized yet. */
	summaryThroughSeq: number;
}

/** What a tool call returned. */
export interface ToolResultView {
	output: string;
	isError: boolean;
}

/** One part of the agent's message. */
export type PartView =
	| { kind: 'text'; text: string }
	| { kind: 'reasoning'; text: string }
	| { kind: 'tool'; callId: string; name: string; argumentsJson: string; result: ToolResultView | null };

/** How a turn that left a notice ended. */
export type NoticeEnding = { kind: 'failed'; reason: FailureReason } | { kind: 'cancelled' } | { kind: 'interrupted' };

/** One message of a session. */
export type MessageView =
	/** `notices`: what Veritas told the agent with this message. */
	| { kind: 'user'; id: string; seq: number; text: string; attachments: string[]; internal: boolean; notices: string[] }
	/** `stopped`: cut off when its turn was stopped or failed. */
	| { kind: 'assistant'; id: string; seq: number; parts: PartView[]; stopped: boolean }
	/** `attempted`: operations a dropped tool batch had started, as `<toolset>.<op>`. */
	| { kind: 'notice'; id: string; seq: number; ending: NoticeEnding; attempted: string[] };

/** A destructive operation the agent asked the member to allow. */
export interface ApprovalView {
	id: string;
	toolset: string;
	op: string;
	argsJson: string;
}

/** A session with its newest messages, as the chat page loads it. */
export interface SessionDetailView {
	session: SessionView;
	messages: MessageView[];
	pending: ApprovalView[];
	/** Set while the agent is answering. */
	liveTurnId: string | null;
	/** Ends of work the agent is told with the member's next message. */
	waitingNotices: { id: string; text: string }[];
}

/** Where a session stands, for following turns nobody here started. */
export interface SessionActivityView {
	liveTurnId: string | null;
	lastSeq: number;
	waitingNotices: number;
}

/** A file the agent may reach. */
export interface FileView {
	path: string;
	size: number;
}

/** A token count as a short figure: `850`, `12.3k`, `4.6M`. */
export function formatTokens(value: number): string {
	if (value < 1000) return String(value);
	// From 999 950 on, thousands would round to `1000k`.
	const [scaled, unit] = value < 999_950 ? [value / 1000, 'k'] : [value / 1_000_000, 'M'];
	return `${scaled.toFixed(1).replace(/\.0$/, '')}${unit}`;
}

/** A byte count in the reader's units. */
export function formatBytes(value: number): string {
	if (value < 1024) return m.bytes({ count: value });
	if (value < 1024 * 1024) return m.kibibytes({ count: (value / 1024).toFixed(1) });
	return m.mebibytes({ count: (value / (1024 * 1024)).toFixed(1) });
}
