/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/torrent/api/` documents.
 */
import { error, fail, type ActionFailure } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import type { FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';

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

/** The failure an action shows for a call app-server refused; anything else is the request's. */
export function refused(e: unknown): ActionFailure<FormError> {
	if (!(e instanceof ClientError)) throw e;
	switch (e.code) {
		case Status.PERMISSION_DENIED:
			return fail(403, { error: 'denied' });
		case Status.NOT_FOUND:
			return fail(404, { error: 'not_found' });
		case Status.ALREADY_EXISTS:
			return fail(409, { error: 'conflict' });
		case Status.INVALID_ARGUMENT:
			return fail(400, { error: 'invalid' });
		case Status.UNAVAILABLE:
			return fail(503, { error: 'agent_offline' });
		case Status.DEADLINE_EXCEEDED:
			return fail(504, { error: 'agent_timeout' });
		case Status.FAILED_PRECONDITION:
			return fail(409, { error: 'qbittorrent', detail: e.details });
		default:
			throw e;
	}
}

/** Run an action's call; what app-server refuses is the action's failure. */
export async function attempt<T>(call: () => Promise<T>): Promise<T | ActionFailure<FormError>> {
	try {
		return await call();
	} catch (e) {
		return refused(e);
	}
}

/** The failure of a form with a value no call was made for; `detail` says what is wrong with it. */
export function invalid(detail?: string): ActionFailure<FormError> {
	return fail(400, detail === undefined ? { error: 'invalid' } : { error: 'invalid', detail });
}

/** A text field of a submitted form; `''` when it is missing. */
export function field(data: FormData, name: string): string {
	const value = data.get(name);
	return typeof value === 'string' ? value : '';
}

/** Every text value a submitted form has for `name`. */
export function fields(data: FormData, name: string): string[] {
	return data.getAll(name).filter((value) => typeof value === 'string');
}

/** The entries of a comma-separated field, trimmed; empty ones are dropped. */
export function listOf(value: string): string[] {
	return value
		.split(',')
		.map((entry) => entry.trim())
		.filter((entry) => entry !== '');
}

/**
 * A speed limit field, entered in KiB/s, as bytes/s: 0 (unlimited) when
 * empty, `null` when not a number.
 */
export function limitOf(data: FormData, name: string): bigint | null {
	const text = field(data, name).trim();
	if (text === '') return 0n;
	const kib = Number(text);
	return Number.isFinite(kib) && kib >= 0 ? BigInt(Math.round(kib * 1024)) : null;
}
