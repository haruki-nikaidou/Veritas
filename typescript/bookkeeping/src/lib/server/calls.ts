/**
 * The pages' calls to app-server: thin adapters over the `api` RPCs, which
 * check every permission themselves. The statuses are the ones
 * `proto/bookkeeping/api/` documents.
 */
import { error, fail, type ActionFailure } from '@sveltejs/kit';
import { ClientError, Status, httpStatus } from 'grpc-client';
import { formErrorMessage, type FormError, type FormErrorCode } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';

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
		case Status.FAILED_PRECONDITION: {
			const code = PRECONDITIONS[e.details];
			if (code === undefined) throw e;
			return fail(409, { error: code });
		}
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
