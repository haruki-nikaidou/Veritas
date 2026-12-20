import { error, redirect } from '@sveltejs/kit';
import { command, form, getRequestEvent, query } from '$app/server';
import { SessionServiceDefinition } from 'app-protobuf/home_agent/api/session';
import { TurnServiceDefinition } from 'app-protobuf/home_agent/api/turn';
import { m } from '#lib/paraglide/messages.js';
import { attempt, required } from '#lib/server/calls.js';
import { checked, field, optional, values } from '#lib/server/form.js';
import { approvalView, messageView, sessionView } from '#lib/server/views.js';
import { reasoningOf, type ModelChoice, type SessionActivityView, type SessionDetailView } from '#lib/views.js';

const sessionService = () => getRequestEvent().locals.grpc.api(SessionServiceDefinition);
const turnService = () => getRequestEvent().locals.grpc.api(TurnServiceDefinition);

/** The models, toolsets and search a session may use, and what the member chose last. */
export const options = query(async () => {
	const listed = await required(sessionService().getOptions({}));
	return {
		models: listed.models.map(
			({ id, displayName, reasoningLevels, defaultReasoning }): ModelChoice => ({
				id,
				name: displayName,
				levels: reasoningLevels.map(reasoningOf).filter((level) => level !== null),
				defaultLevel: reasoningOf(defaultReasoning)
			})
		),
		defaultModelId: listed.defaultModelId ?? null,
		toolsets: listed.toolsets.map(({ namespace, description, defaultOn }) => ({ namespace, description, defaultOn })),
		search: listed.search,
		preferences: {
			modelId: listed.preferences?.modelId ?? null,
			reasoning: reasoningOf(listed.preferences?.reasoning)
		}
	};
});

/** Set the model and thinking level new sessions start with. */
export const savePreferences = form('unchecked', async (data: { model: string; reasoning: string }) => {
	await attempt(() =>
		sessionService().updatePreferences({
			modelId: optional(data, 'model'),
			reasoning: optional(data, 'reasoning')
		})
	);
	return { done: 'preferences_saved' as const };
});

/** The member's sessions, most recently updated first. */
export const sessions = query(async () => {
	const listed = await required(sessionService().listSessions({}));
	return listed.sessions.map(sessionView);
});

/** Session `id` with its newest messages, its pending approvals and the turn in progress. */
export const session = query('unchecked', async (id: string): Promise<SessionDetailView> => {
	if (typeof id !== 'string') error(400, m.error_invalid());
	const detail = await required(sessionService().getSession({ id }));
	if (detail.session === undefined) error(404, m.error_not_found());
	return {
		session: sessionView(detail.session),
		messages: detail.messages.map(messageView).filter((message) => message !== null),
		pending: detail.pendingApprovals.map(approvalView),
		liveTurnId: detail.liveTurnId ?? null,
		waitingNotices: detail.waitingNotices.map(({ id, text }) => ({ id, text }))
	};
});

/** Where session `id` stands: its live turn, last message and waiting notices. */
export const sessionActivity = query('unchecked', async (id: string): Promise<SessionActivityView> => {
	if (typeof id !== 'string') error(400, m.error_invalid());
	const activity = await required(sessionService().getSessionActivity({ id }));
	return {
		liveTurnId: activity.liveTurnId ?? null,
		lastSeq: Number(activity.lastSeq),
		waitingNotices: activity.waitingNotices
	};
});

/** Replace the title, model, thinking level, toolsets and internet access of session `session`. */
export const updateSession = form(
	'unchecked',
	async (data: {
		session: string;
		title: string;
		model: string;
		reasoning: string;
		toolsets: string[];
		internet: boolean;
	}) => {
		await attempt(() =>
			sessionService().updateSession({
				id: field(data, 'session'),
				title: field(data, 'title').trim(),
				modelId: optional(data, 'model'),
				reasoning: optional(data, 'reasoning'),
				toolsets: values(data, 'toolsets'),
				internet: checked(data, 'internet')
			})
		);
		return { done: 'session_updated' as const };
	}
);

/** Have the model title session `sessionId` anew from the whole conversation. */
export const regenerateTitle = command('unchecked', async ({ sessionId }: { sessionId: string }) => {
	if (typeof sessionId !== 'string') error(400, m.error_invalid());
	await required(sessionService().regenerateTitle({ id: sessionId }));
	void session(sessionId).refresh();
	void sessions().refresh();
});

/** Delete session `session` with its messages and files, then start a new one. */
export const deleteSession = form('unchecked', async (data: { session: string }) => {
	await attempt(() => sessionService().deleteSession({ id: field(data, 'session') }));
	redirect(303, '/');
});

/**
 * Start a session with the member's first message. A session whose first
 * message is refused is deleted again, so no empty session stays behind.
 */
export const startSession = command(
	'unchecked',
	async (input: {
		text: string;
		modelId: string | null;
		reasoning: string | null;
		toolsets: string[];
		internet: boolean;
	}) => {
		const { text, modelId, reasoning, toolsets, internet } = input;
		if (
			typeof text !== 'string' ||
			(modelId !== null && typeof modelId !== 'string') ||
			(reasoning !== null && typeof reasoning !== 'string') ||
			!Array.isArray(toolsets) ||
			!toolsets.every((namespace) => typeof namespace === 'string') ||
			typeof internet !== 'boolean'
		) {
			error(400, m.error_invalid());
		}
		const created = await required(
			sessionService().createSession({
				modelId: modelId ?? undefined,
				reasoning: reasoning ?? undefined,
				toolsets,
				internet
			})
		);
		try {
			await required(turnService().sendMessage({ sessionId: created.id, text, attachments: [] }));
		} catch (e) {
			await sessionService()
				.deleteSession({ id: created.id })
				.catch(() => undefined);
			throw e;
		}
		void sessions().refresh();
		return { id: created.id };
	}
);
