import { isHttpError } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';

/** The sentence for a remote command or a fetch that failed, as its error says it. */
export function errorMessage(e: unknown): string {
	if (isHttpError(e) && e.body.message) return e.body.message;
	return m.error_failed();
}
