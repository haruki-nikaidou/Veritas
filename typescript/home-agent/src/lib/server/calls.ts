/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/home_agent/api/` documents.
 */
import { error } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import { formErrorMessage, type FormErrorCode } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { refuse } from '#lib/server/form.js';

/** The FAILED_PRECONDITION details the RPCs answer with, and what each means here. */
const PRECONDITIONS: Partial<Record<string, FormErrorCode>> = {
	'turn in progress': 'busy',
	'no search backend': 'no_search',
	'no storage is configured': 'no_storage',
	'no AI model is configured': 'no_model'
};

/** The RESOURCE_EXHAUSTED details the RPCs answer with, and what each means here. */
const EXHAUSTED: Partial<Record<string, FormErrorCode>> = {
	'AI budget exhausted': 'budget',
	'storage limit reached': 'storage_full'
};

/** What a refusal with a detail means here, if the page explains it. */
function explained(e: ClientError): FormErrorCode | undefined {
	switch (e.code) {
		case Status.FAILED_PRECONDITION:
			return PRECONDITIONS[e.details];
		case Status.RESOURCE_EXHAUSTED:
			return EXHAUSTED[e.details];
		default:
			return undefined;
	}
}

/**
 * The result of a call a page, an endpoint or a remote function can't do
 * without; a refusal is its HTTP error, with a message for the reader.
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
				error(400, e.details || m.error_invalid());
			case Status.FAILED_PRECONDITION:
			case Status.RESOURCE_EXHAUSTED: {
				const code = explained(e);
				if (code === undefined) throw e;
				error(httpStatus(e.code), formErrorMessage({ error: code }));
			}
			default:
				error(httpStatus(e.code));
		}
	}
}

/** Refuse a form for a call app-server refused; anything else is the request's. */
export function refused(e: unknown): never {
	if (!(e instanceof ClientError)) throw e;
	switch (e.code) {
		case Status.PERMISSION_DENIED:
			refuse({ error: 'denied' });
		case Status.NOT_FOUND:
			refuse({ error: 'not_found' });
		case Status.ALREADY_EXISTS:
			refuse({ error: 'conflict' });
		case Status.INVALID_ARGUMENT:
			refuse({ error: 'invalid', detail: e.details || undefined });
		case Status.FAILED_PRECONDITION:
		case Status.RESOURCE_EXHAUSTED: {
			const code = explained(e);
			if (code === undefined) throw e;
			refuse({ error: code });
		}
		default:
			throw e;
	}
}

/** Run a form's call; what app-server refuses refuses the form. */
export async function attempt<T>(call: () => Promise<T>): Promise<T> {
	try {
		return await call();
	} catch (e) {
		refused(e);
	}
}
