import { m } from '#lib/paraglide/messages.js';

/** Why a form or a call was refused, as the page explains it. */
export type FormErrorCode =
	| 'denied'
	| 'not_found'
	| 'conflict'
	| 'invalid'
	| 'busy'
	| 'no_search'
	| 'no_storage'
	| 'no_model'
	| 'budget'
	| 'storage_full';

/** A refusal of a form (`refuse(FormError)` in `#lib/server/form.js`). */
export type FormError = {
	error: FormErrorCode;
	/** A message to show as is: what is wrong with a value. */
	detail?: string;
};

/** The sentence a page shows for `e`. */
export function formErrorMessage(e: FormError): string {
	switch (e.error) {
		case 'denied':
			return m.error_denied();
		case 'not_found':
			return m.error_not_found();
		case 'conflict':
			return m.error_conflict();
		case 'invalid':
			return e.detail ?? m.error_invalid();
		case 'busy':
			return m.error_busy();
		case 'no_search':
			return m.error_no_search();
		case 'no_storage':
			return m.error_no_storage();
		case 'no_model':
			return m.error_no_model();
		case 'budget':
			return m.error_budget();
		case 'storage_full':
			return m.error_storage_full();
	}
}
