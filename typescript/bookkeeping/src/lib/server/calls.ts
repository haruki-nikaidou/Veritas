/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/bookkeeping/api/` documents.
 */
import { error } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import { formErrorMessage, type FormErrorCode } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { refuse } from '#lib/server/form.js';

/** The FAILED_PRECONDITION details the RPCs answer with, and what each means here. */
const PRECONDITIONS: Partial<Record<string, FormErrorCode>> = {
	'currency in use': 'currency_in_use',
	'category has subcategories': 'category_has_children',
	'account has transactions': 'account_in_use',
	'payment not due': 'not_due',
	'payout not due': 'payout_not_due'
};

/**
 * The result of a call a page or a remote function can't do without; a
 * refusal is its HTTP error, with a message for the reader.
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
			case Status.FAILED_PRECONDITION: {
				const code = PRECONDITIONS[e.details];
				if (code === undefined) throw e;
				error(409, formErrorMessage({ error: code }));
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
			refuse({ error: 'invalid' });
		case Status.FAILED_PRECONDITION: {
			const code = PRECONDITIONS[e.details];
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
