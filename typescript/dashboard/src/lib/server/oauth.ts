/**
 * The pages of an authorization or logout request, on the web server's
 * side. The request and its rules live in app-server
 * (`proto/connection/edge/authorization.proto`, `logout.proto`): a page
 * renders what it is given, and each form calls one RPC and goes where
 * the answer says.
 */
import { redirect } from '@sveltejs/kit';
import { Status } from 'grpc-client';
import { field } from '#lib/server/form.js';
import { SIGN_IN_PAGE } from '#lib/server/session.js';
import { statusOf } from '#lib/server/sign-in.js';

export const ERROR_PAGE = '/oauth/error';

/** The request is gone: expired, finished, or never there. */
export function expired(): never {
	redirect(303, `${ERROR_PAGE}?error=request_expired`);
}

/** `?request=` of a page; without one, `expired()`. */
export function requestOf(url: URL): string {
	return url.searchParams.get('request') || expired();
}

/**
 * The request a query is about, its argument: the page's `?request=`.
 * Without one, `expired()`.
 */
export function requestArg(request: unknown): string {
	return (typeof request === 'string' && request) || expired();
}

/** The request a form is about, from its hidden `request` field. Without one, `expired()`. */
export function submittedRequest(data: { request: string }): string {
	return field(data, 'request') || expired();
}

/** The page that goes on with `request` once the member is signed in. */
export function continuePage(request: string): string {
	return `/oauth/continue?request=${encodeURIComponent(request)}`;
}

/** The sign-in form, which goes on with `request` once the member signed in. */
export function signInPage(request: string): string {
	return `${SIGN_IN_PAGE}?return_to=${encodeURIComponent(continuePage(request))}`;
}

/** Run an edge call about a waiting request; NOT_FOUND is `expired()`, anything else rethrows. */
export async function waiting<T>(call: () => Promise<T>): Promise<T> {
	try {
		return await call();
	} catch (e) {
		if (statusOf(e) === Status.NOT_FOUND) expired();
		throw e;
	}
}

/** Go where app-server says: it built the URL. */
export function follow(location: string): never {
	redirect(303, location, { external: true });
}
