/**
 * The session, which this app shares with the dashboard. A deliberate small
 * copy of `typescript/dashboard/src/lib/server/session.ts`: the dashboard is
 * core code, so nothing is moved out of it. This app never sets the cookie;
 * it reads it, and forgets it only on sign-out.
 */
import { SESSION_COOKIE_DOMAIN } from '$app/env/private';
import type { Cookies, RequestEvent } from '@sveltejs/kit';
import { SessionServiceDefinition } from 'app-protobuf/auth/api/session';
import { MemberServiceDefinition, type Member } from 'app-protobuf/membership/api/member';
import { ClientError, Status, type Backend, type Clients, type EndUser } from 'grpc-client';

/**
 * The session cookie. `auth` owns its name and format
 * (`modules/auth/src/rpc/http/mod.rs`): `ses_` and 43 base64url characters.
 * The dashboard sets it, with `Domain` when `SESSION_COOKIE_DOMAIN` is set.
 */
export const SESSION_COOKIE = '__Secure-airi_session';

const SESSION_TOKEN = /^ses_[A-Za-z0-9_-]{43}$/;

/** Where the cookie is sent: this host, or every host under `SESSION_COOKIE_DOMAIN`. */
const scope = SESSION_COOKIE_DOMAIN === undefined ? {} : { domain: SESSION_COOKIE_DOMAIN };

/** The signed-in member of a request, and the clients that call app-server for it. */
export interface Session {
	member: Member | null;
	grpc: Clients;
}

/**
 * Resolve the request's session cookie. Without a cookie, or with one
 * app-server no longer accepts (expired, revoked, or its member inactive),
 * the request is signed out; any other failure is the request's. The cookie
 * stays: clearing it is the dashboard's.
 */
export async function resolveSession(backend: Backend, event: RequestEvent): Promise<Session> {
	const user: EndUser = {
		ip: event.getClientAddress(),
		userAgent: event.request.headers.get('user-agent') ?? undefined
	};
	const token = event.cookies.get(SESSION_COOKIE);
	if (token === undefined || !SESSION_TOKEN.test(token)) return { member: null, grpc: backend.as(user) };

	const grpc = backend.as({ ...user, sessionToken: token });
	try {
		return { member: await grpc.api(MemberServiceDefinition).getSelf({}), grpc };
	} catch (error) {
		if (!(error instanceof ClientError && error.code === Status.UNAUTHENTICATED)) throw error;
		return { member: null, grpc: backend.as(user) };
	}
}

/**
 * Sign out: end this browser's session in app-server and forget its cookie,
 * which signs the dashboard out too.
 */
export async function endSession(locals: App.Locals, cookies: Cookies): Promise<void> {
	const sessions = locals.grpc.api(SessionServiceDefinition);
	const current = (await sessions.listSessions({})).sessions.find((session) => session.current);
	if (current !== undefined) await sessions.revokeSession({ sessionId: current.id });
	// A removal only matches with the `Domain` the cookie was set with; `__Secure-` needs `Secure` on it too.
	cookies.delete(SESSION_COOKIE, { path: '/', secure: true, ...scope });
}
