/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/stream/api/` documents; a refusal's message is a code
 * (`detailMessage` in `#lib/form-error.js` words it).
 */
import { error } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import { detailMessage, type FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { refuse } from '#lib/server/form.js';

/**
 * The result of a call a page or a remote function can't do without; a
 * refusal is its HTTP error, with a message for the reader.
 */
export async function required<T>(call: Promise<T>): Promise<T> {
	try {
		return await call;
	} catch (e) {
		raise(e);
	}
}

/** Throw what app-server refused a call with as its HTTP error; anything else as it is. */
export function raise(e: unknown): never {
	if (!(e instanceof ClientError)) throw e;
	switch (e.code) {
		case Status.PERMISSION_DENIED:
			error(403, m.error_denied());
		case Status.NOT_FOUND:
			error(404, m.error_not_found());
		case Status.UNAVAILABLE:
			error(503, detailMessage(e.details) ?? m.error_bucket_unavailable());
		case Status.FAILED_PRECONDITION:
			error(409, detailMessage(e.details) ?? m.error_refused());
		case Status.ALREADY_EXISTS:
			error(409, detailMessage(e.details) ?? m.error_conflict());
		case Status.INVALID_ARGUMENT:
			error(400, detailMessage(e.details) ?? m.error_invalid());
		default:
			error(httpStatus(e.code));
	}
}

/** How a page explains a call app-server refused; `null` for anything else, which is the request's. */
export function formErrorOf(e: unknown): FormError | null {
	if (!(e instanceof ClientError)) return null;
	const known = detailMessage(e.details) !== undefined;
	switch (e.code) {
		case Status.PERMISSION_DENIED:
			return { error: 'denied' };
		case Status.NOT_FOUND:
			return { error: 'not_found' };
		case Status.UNAVAILABLE:
			return { error: 'unavailable', detail: e.details };
		case Status.FAILED_PRECONDITION:
			return { error: 'refused', detail: e.details };
		case Status.ALREADY_EXISTS:
			return known ? { error: 'refused', detail: e.details } : { error: 'conflict' };
		case Status.INVALID_ARGUMENT:
			return known ? { error: 'refused', detail: e.details } : { error: 'invalid' };
		default:
			return null;
	}
}

/** Refuse a form for a call app-server refused; anything else is the request's. */
export function refused(e: unknown): never {
	const failure = formErrorOf(e);
	if (failure === null) throw e;
	refuse(failure);
}

/** Run a form's call; what app-server refuses refuses the form. */
export async function attempt<T>(call: () => Promise<T>): Promise<T> {
	try {
		return await call();
	} catch (e) {
		refused(e);
	}
}
