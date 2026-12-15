import { SESSION_COOKIE_DOMAIN } from '$app/env/private';
import { error, type Cookies, type RequestEvent } from '@sveltejs/kit';
import { SessionServiceDefinition } from 'app-protobuf/auth/api/session';
import { MemberServiceDefinition, type Member } from 'app-protobuf/membership/api/member';
import { ClientError, Status, type Backend, type Clients, type EndUser } from 'grpc-client';

/**
 * The session cookie. `auth` owns its name and format
 * (`modules/auth/src/rpc/http/mod.rs`), because Rust reads it too: `ses_`
 * and 43 base64url characters, `HttpOnly; Secure; SameSite=Lax; Path=/`,
 * with `Domain` when `SESSION_COOKIE_DOMAIN` is set.
 */
export const SESSION_COOKIE = '__Secure-airi_session';

const SESSION_TOKEN = /^ses_[A-Za-z0-9_-]{43}$/;

/** Where the cookie is sent: this host, or every host under `SESSION_COOKIE_DOMAIN`. */
const scope = SESSION_COOKIE_DOMAIN === undefined ? {} : { domain: SESSION_COOKIE_DOMAIN };

/** Keep the session `token` in the browser, until `expires` when known. */
export function setSessionCookie(cookies: Cookies, token: string, expires: Date | undefined) {
	cookies.set(SESSION_COOKIE, token, { path: '/', httpOnly: true, secure: true, sameSite: 'lax', expires, ...scope });
}

/** Forget the session cookie. */
export function clearSessionCookie(cookies: Cookies) {
	// A removal only matches with the `Domain` the cookie was set with; `__Secure-` needs `Secure` on it too.
	cookies.delete(SESSION_COOKIE, { path: '/', secure: true, ...scope });
}

/**
 * Sign out: end this browser's session in app-server and forget its
 * cookie. Signed out already, only the second.
 */
export async function endSession(locals: App.Locals, cookies: Cookies): Promise<void> {
	if (locals.member !== null) {
		const sessions = locals.grpc.api(SessionServiceDefinition);
		const current = (await sessions.listSessions({})).sessions.find((session) => session.current);
		if (current !== undefined) await sessions.revokeSession({ sessionId: current.id });
	}
	clearSessionCookie(cookies);
}

/**
 * The sign-in page; `return_to` is where to go once signed in. Rust sends
 * browsers here too (`auth::utils::upstream`).
 */
export const SIGN_IN_PAGE = '/sign-in';

/** The signed-in member of a request, and the clients that call app-server for it. */
export interface Session {
	member: Member | null;
	grpc: Clients;
}

/**
 * Resolve the request's session cookie. A cookie app-server no longer accepts
 * (expired, revoked, or its member inactive) is cleared, and the request
 * goes on signed out; any other failure is the request's.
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
		clearSessionCookie(event.cookies);
		return { member: null, grpc: backend.as(user) };
	}
}

/**
 * The name to show for the signed-in member of a members-only page. The
 * hook has sent every signed-out visitor of one to sign in.
 */
export function memberName(locals: App.Locals): string {
	if (locals.member === null) error(401, 'Not signed in');
	return locals.member.displayName || locals.member.username || '';
}

