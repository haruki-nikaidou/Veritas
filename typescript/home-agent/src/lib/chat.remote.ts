/**
 * The chat's actions. Each answers what the chat follows next, if anything,
 * and refreshes nothing itself: the chat refreshes its session when the
 * turn's events end.
 */
import { error } from '@sveltejs/kit';
import { command, getRequestEvent } from '$app/server';
import { TurnServiceDefinition } from 'app-protobuf/home_agent/api/turn';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';

const turnService = () => getRequestEvent().locals.grpc.api(TurnServiceDefinition);

/** Send the member's message with files under /session attached; the turn answering it. */
export const sendMessage = command(
	'unchecked',
	async ({ sessionId, text, attachments }: { sessionId: string; text: string; attachments: string[] }) => {
		if (
			typeof sessionId !== 'string' ||
			typeof text !== 'string' ||
			!Array.isArray(attachments) ||
			!attachments.every((path) => typeof path === 'string')
		) {
			error(400, m.error_invalid());
		}
		const { turnId } = await required(turnService().sendMessage({ sessionId, text, attachments }));
		return { turnId };
	}
);

/** Stop the turn in progress, if any. */
export const cancelTurn = command('unchecked', async ({ sessionId }: { sessionId: string }) => {
	if (typeof sessionId !== 'string') error(400, m.error_invalid());
	await required(turnService().cancelTurn({ sessionId }));
});

/** Allow or refuse a pending approval; the turn telling the agent. */
export const decideApproval = command(
	'unchecked',
	async ({ sessionId, approvalId, approve }: { sessionId: string; approvalId: string; approve: boolean }) => {
		if (typeof sessionId !== 'string' || typeof approvalId !== 'string' || typeof approve !== 'boolean') {
			error(400, m.error_invalid());
		}
		const { turnId } = await required(turnService().decideApproval({ sessionId, approvalId, approve }));
		return { turnId };
	}
);
