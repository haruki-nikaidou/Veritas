/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/torrent/api/` documents.
 */
import { error } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import type { FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { refuse } from '#lib/server/form.js';

/**
 * The result of a call a page or a remote function can't do without; a
 * refusal is its HTTP error, with a message for the reader. qBittorrent's
 * refusal (FAILED_PRECONDITION) is shown in qBittorrent's own words.
 */
export async function required<T>(call: Promise<T>): Promise<T> {
	try {
		return await call;
	} catch (e) {
		if (!(e instanceof ClientError)) throw e;
		switch (e.code) {
			case Status.PERMISSION_DENIED:
				error(403, m.error_denied());
			case Status.NOT_FOUND:
				error(404, m.error_not_found());
			case Status.ALREADY_EXISTS:
				error(409, m.error_conflict());
			case Status.INVALID_ARGUMENT:
				error(400, m.error_invalid());
			case Status.UNAVAILABLE:
				error(503, m.error_agent_offline());
			case Status.DEADLINE_EXCEEDED:
				error(504, m.error_agent_timeout());
			case Status.FAILED_PRECONDITION:
				error(409, e.details || m.error_qbittorrent());
			default:
				error(httpStatus(e.code));
		}
	}
}

/** How a page explains a call app-server refused; `null` for anything else, which is the request's. */
export function formErrorOf(e: unknown): FormError | null {
	if (!(e instanceof ClientError)) return null;
	switch (e.code) {
		case Status.PERMISSION_DENIED:
			return { error: 'denied' };
		case Status.NOT_FOUND:
			return { error: 'not_found' };
		case Status.ALREADY_EXISTS:
			return { error: 'conflict' };
		case Status.INVALID_ARGUMENT:
			return { error: 'invalid' };
		case Status.UNAVAILABLE:
			return { error: 'agent_offline' };
		case Status.DEADLINE_EXCEEDED:
			return { error: 'agent_timeout' };
		case Status.FAILED_PRECONDITION:
			return { error: 'qbittorrent', detail: e.details };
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
