import { m } from '#lib/paraglide/messages.js';

/** Why a form was refused, as the page explains it. */
export type FormErrorCode =
	| 'denied'
	| 'not_found'
	| 'conflict'
	| 'invalid'
	| 'currency_in_use'
	| 'category_has_children'
	| 'account_in_use'
	| 'not_due'
	| 'payout_not_due'
	| 'institution_clash';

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
		case 'currency_in_use':
			return m.error_currency_in_use();
		case 'category_has_children':
			return m.error_category_has_children();
		case 'account_in_use':
			return m.error_account_in_use();
		case 'not_due':
			return m.error_not_due();
		case 'payout_not_due':
			return m.error_payout_not_due();
		case 'institution_clash':
			return m.error_institution_clash();
	}
}
