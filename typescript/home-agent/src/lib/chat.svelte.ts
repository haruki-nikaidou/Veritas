/**
 * The chat page's state: the session's saved messages and pending approvals
 * (the `session` query's), and the turn being followed as it streams from
 * `/s/[id]/events/[turn]` (`TurnEvent`s as JSON). A turn's stream may go on
 * after its reply ends, to tell the session's new title.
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
	titled?: string;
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
	/** The turn followed last. */
	#turn: string | null = null;
	/** Whether the followed turn ended, though its stream may go on. */
	#ended = false;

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
		this.#turn = turnId;
		this.#reloaded = false;
		this.#ended = false;
		this.status = 'streaming';
		this.live = [];
		this.outgoing = outgoing;
		const source = new EventSource(resolve('/s/[id]/events/[turn]', { id: this.#sessionId, turn: turnId }));
		this.#source = source;
		source.onmessage = (message: MessageEvent<string>) => this.#apply(JSON.parse(message.data) as TurnEventJson);
		source.addEventListener('end', () => this.#close(source));
		source.addEventListener('failed', () => this.#close(source));
		// A dropped connection reconnects from the last event by itself; a refused one is closed.
		source.onerror = () => {
			if (source.readyState === EventSource.CLOSED) this.#close(source);
		};
	}

	/** Stop following, without loading the session again (the page is going away). */
	close() {
		this.#source?.close();
		this.#source = null;
	}

	/** `source`'s stream is over: stop following it, ending its turn unless it ended already. */
	#close(source: EventSource) {
		if (this.#source !== source) return;
		this.close();
		if (!this.#ended) void this.#end();
	}

	#apply(event: TurnEventJson) {
		// The session's new title, after its first reply.
		if (event.titled !== undefined) {
			void this.#refresh();
			return;
		}
		const live = this.live;
		if (live === null) return;
		if (event.compacted !== undefined) {
			void this.#refresh();
			return;
		}
		if (event.completed !== undefined || event.failed !== undefined || event.cancelled !== undefined) {
			void this.#end();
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

	/** The followed turn ended: show its saved messages in place of the streamed ones. */
	async #end() {
		this.#ended = true;
		const turn = this.#turn;
		try {
			await this.#refresh();
		} finally {
			// Unless another turn is followed by now.
			if (this.#turn === turn) {
				this.#asked = [];
				this.#decided = [];
				this.live = null;
				this.outgoing = null;
				this.status = 'idle';
			}
		}
	}
}
