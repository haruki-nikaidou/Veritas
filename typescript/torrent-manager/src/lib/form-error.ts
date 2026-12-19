import { m } from '#lib/paraglide/messages.js';

/** Why a form was refused, as the page explains it. */
export type FormErrorCode =
	| 'denied'
	| 'not_found'
	| 'conflict'
	| 'invalid'
	| 'agent_offline'
	| 'agent_timeout'
	| 'qbittorrent';

/** Why a form was refused (`refuse(FormError)` in `#lib/server/form.js`). */
export type FormError = {
	error: FormErrorCode;
	/** A message to show as is: qBittorrent's own words, or what is wrong with a value. */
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
		case 'agent_offline':
			return m.error_agent_offline();
		case 'agent_timeout':
			return m.error_agent_timeout();
		case 'qbittorrent':
			return e.detail || m.error_qbittorrent();
	}
}
