/** The RPCs' messages turned into what the pages show (`#lib/views.js`). */
import { turnFailureToJSON, type Approval, type Message, type Part, type Session } from 'app-protobuf/home_agent/api/session';
import type { FileEntry } from 'app-protobuf/home_agent/api/file';
import {
	failureOf,
	reasoningOf,
	type ApprovalView,
	type FileView,
	type MessageView,
	type NoticeEnding,
	type PartView,
	type SessionView
} from '#lib/views.js';

export function sessionView(session: Session): SessionView {
	return {
		id: session.id,
		title: session.title,
		modelId: session.modelId ?? null,
		reasoning: reasoningOf(session.reasoning),
		toolsets: session.toolsets,
		internet: session.internet,
		contextTokens: Number(session.contextTokens),
		summaryThroughSeq: Number(session.summaryThroughSeq)
	};
}

function partView(part: Part): PartView | null {
	if (part.text !== undefined) return { kind: 'text', text: part.text };
	if (part.reasoning !== undefined) return { kind: 'reasoning', text: part.reasoning };
	if (part.toolCall !== undefined) {
		const { callId, name, argumentsJson, result } = part.toolCall;
		return {
			kind: 'tool',
			callId,
			name,
			argumentsJson,
			result: result === undefined ? null : { output: result.output, isError: result.isError }
		};
	}
	return null;
}

/** A message; one with no body this app knows is left out. */
export function messageView(message: Message): MessageView | null {
	const base = { id: message.id, seq: Number(message.seq) };
	if (message.user !== undefined) {
		const { text, attachments, internal, notices } = message.user;
		return { kind: 'user', ...base, text, attachments, internal, notices };
	}
	if (message.assistant !== undefined) {
		const parts = message.assistant.parts.map(partView).filter((part) => part !== null);
		return { kind: 'assistant', ...base, parts, stopped: message.assistant.stopped };
	}
	if (message.notice !== undefined) {
		const { failed, interrupted, attempted } = message.notice;
		const ending: NoticeEnding =
			failed !== undefined
				? { kind: 'failed', reason: failureOf(turnFailureToJSON(failed)) }
				: interrupted !== undefined
					? { kind: 'interrupted' }
					: { kind: 'cancelled' };
		return { kind: 'notice', ...base, ending, attempted };
	}
	return null;
}

export function approvalView({ id, toolset, op, argsJson }: Approval): ApprovalView {
	return { id, toolset, op, argsJson };
}

export function fileView(entry: FileEntry): FileView {
	return { path: entry.path, size: Number(entry.sizeBytes) };
}
