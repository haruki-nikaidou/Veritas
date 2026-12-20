/**
 * The chat page's state: the session's saved messages and pending approvals
 * (the `session` query's), and the turn being followed as it streams from
 * `/s/[id]/events/[turn]` (`TurnEvent`s as JSON).
 */
import { resolve } from '$app/paths';
import type { ApprovalView, PartView, SessionDetailView } from '#lib/views.js';

/** A `TurnEvent` as `TurnEvent.toJSON` writes it. */
interface TurnEventJson {
	started?: object;
	compacted?: object;
	textDelta?: string;
	reasoningDelta?: string;
	toolCall?: { callId?: string; name?: string; argumentsJson?: string };
	toolResult?: { callId?: string; output?: string; isError?: boolean };
	turnRetried?: object;
	approvalRequested?: { id?: string; toolset?: string; op?: string; argsJson?: string };
	completed?: object;
	failed?: string;
	cancelled?: object;
}

/** What the member sent, shown until the session's messages include it. */
export interface Outgoing {
	text: string;
	attachments: string[];
}

export class Chat {
	/** `streaming` while a turn is followed. */
	status = $state<'idle' | 'streaming'>('idle');
	/** The agent's message of the followed turn, as far as it streamed. */
	live = $state<PartView[] | null>(null);
	/** The member's message of the followed turn, until the session shows it. */
	outgoing = $state<Outgoing | null>(null);

	/** Approvals asked during the followed turn, which the session does not list yet. */
	#asked = $state<ApprovalView[]>([]);
	/** Approvals decided here, which the session may still list until it is loaded again. */
	#decided = $state<string[]>([]);

	readonly #sessionId: string;
	readonly #detail: () => SessionDetailView;
	readonly #refresh: () => Promise<void>;
	#source: EventSource | null = null;
	/** Turns followed already: a session loaded before its turn ended must not replay it. */
	readonly #followed = new Set<string>();
	/** Whether the followed turn's session was loaded again once the agent began answering. */
	#reloaded = false;

	/**
	 * `detail` reads the session query's value; `refresh` loads it again
	 * (and whatever else the turn may have changed).
	 */
	constructor(sessionId: string, detail: () => SessionDetailView, refresh: () => Promise<void>) {
		this.#sessionId = sessionId;
		this.#detail = detail;
		this.#refresh = refresh;
	}

	/** The session's saved messages, oldest first. */
	get messages() {
		return this.#detail().messages;
	}

	/** The approvals waiting for the member. */
	get pending(): ApprovalView[] {
		const listed = this.#detail().pending;
		const asked = this.#asked.filter((approval) => !listed.some((known) => known.id === approval.id));
		return [...listed, ...asked].filter((approval) => !this.#decided.includes(approval.id));
	}

	/** Follow the session's turn in progress, if it has one this chat has not followed. */
	resume() {
		const turnId = this.#detail().liveTurnId;
		if (turnId !== null && this.status === 'idle' && !this.#followed.has(turnId)) this.follow(turnId);
	}

	/** Note an approval as decided, so it leaves the list before the session loads again. */
	decided(approvalId: string) {
		this.#decided.push(approvalId);
	}

	/** Follow turn `turnId` from its first event; `outgoing` is the member's message it answers. */
	follow(turnId: string, outgoing: Outgoing | null = null) {
		this.close();
		this.#followed.add(turnId);
		this.#reloaded = false;
		this.status = 'streaming';
		this.live = [];
		this.outgoing = outgoing;
		const source = new EventSource(resolve('/s/[id]/events/[turn]', { id: this.#sessionId, turn: turnId }));
		this.#source = source;
		source.onmessage = (message: MessageEvent<string>) => this.#apply(JSON.parse(message.data) as TurnEventJson);
		source.addEventListener('end', () => void this.#finish(source));
		source.addEventListener('failed', () => void this.#finish(source));
		// A dropped connection reconnects from the last event by itself; a refused one is closed.
		source.onerror = () => {
			if (source.readyState === EventSource.CLOSED) void this.#finish(source);
		};
	}

	/** Stop following, without loading the session again (the page is going away). */
	close() {
		this.#source?.close();
		this.#source = null;
	}

	#apply(event: TurnEventJson) {
		const live = this.live;
		if (live === null) return;
		if (event.compacted !== undefined) {
			void this.#refresh();
			return;
		}
		if (event.completed !== undefined || event.failed !== undefined || event.cancelled !== undefined) {
			if (this.#source !== null) void this.#finish(this.#source);
			return;
		}
		if (event.approvalRequested !== undefined) {
			const { id = '', toolset = '', op = '', argsJson = '{}' } = event.approvalRequested;
			this.#asked.push({ id, toolset, op, argsJson });
			return;
		}
		if (event.started !== undefined) return;
		// The agent began answering: the member's message is saved by now.
		if (!this.#reloaded) {
			this.#reloaded = true;
			void this.#refresh().then(() => {
				if (this.live === live) this.outgoing = null;
			});
		}
		if (event.textDelta !== undefined) this.#extend(live, 'text', event.textDelta);
		else if (event.reasoningDelta !== undefined) this.#extend(live, 'reasoning', event.reasoningDelta);
		else if (event.toolCall !== undefined) {
			const { callId = '', name = '', argumentsJson = '{}' } = event.toolCall;
			live.push({ kind: 'tool', callId, name, argumentsJson, result: null });
		} else if (event.toolResult !== undefined) {
			const { callId = '', output = '', isError = false } = event.toolResult;
			const call = live.find((part) => part.kind === 'tool' && part.callId === callId);
			if (call?.kind === 'tool') call.result = { output, isError };
		} else if (event.turnRetried !== undefined) {
			// The model call is retried: what it wrote since the last tool result is gone.
			let keep = live.length;
			while (keep > 0 && live[keep - 1].kind !== 'tool') keep -= 1;
			live.splice(keep);
		}
	}

	/** Extend the last part when it is of `kind`, else start one. */
	#extend(live: PartView[], kind: 'text' | 'reasoning', delta: string) {
		const last = live.at(-1);
		if (last?.kind === kind) last.text += delta;
		else live.push({ kind, text: delta });
	}

	async #finish(source: EventSource) {
		if (this.#source !== source) return;
		this.close();
		// The saved messages replace the streamed ones once they are loaded.
		try {
			await this.#refresh();
		} finally {
			// Unless another turn is followed by now.
			if (this.#source === null) {
				this.#asked = [];
				this.#decided = [];
				this.live = null;
				this.outgoing = null;
				this.status = 'idle';
			}
		}
	}
}
