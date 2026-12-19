import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { SessionServiceDefinition } from 'app-protobuf/auth/api/session';
import { required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';
import { clearSessionCookie, SIGN_IN_PAGE } from '#lib/server/session.js';
import { guarded } from '#lib/server/step-up.js';
import { deviceOf } from '#lib/user-agent.js';

/** Where the signed-in member is signed in. Ending a session needs a recent authentication. */

function sessionService() {
	const { locals } = getRequestEvent();
	if (locals.member === null) error(401, 'Not signed in');
	return locals.grpc.api(SessionServiceDefinition);
}

/** The member's sessions. */
export const sessions = query(async () => {
	const { sessions } = await required(sessionService().listSessions({}));
	return sessions.map((session) => ({
		id: session.id,
		device: deviceOf(session.userAgent),
		ip: session.ip ?? null,
		lastSeenAt: session.lastSeenAt ?? null,
		createdAt: session.createdAt ?? null,
		current: session.current
	}));
});

/**
 * End a session, `revokeSession.for(sessionId)`; ending this one (`current`
 * is `'true'`) signs the member out here.
 */
export const revokeSession = form('unchecked', async (data: { id: string; current: string }) => {
	const event = getRequestEvent();
	const sessionId = field(data, 'id');
	await guarded(event, () => sessionService().revokeSession({ sessionId }));
	if (field(data, 'current') === 'true') {
		clearSessionCookie(event.cookies);
		redirect(303, SIGN_IN_PAGE);
	}
	return { done: 'revoked' as const };
});

/** End every session but this one; the result counts them. */
export const revokeOtherSessions = form('unchecked', async () => {
	const { revoked } = await guarded(getRequestEvent(), () => sessionService().revokeOtherSessions({}));
	return { revoked };
});
