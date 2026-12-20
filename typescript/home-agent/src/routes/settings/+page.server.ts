import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import type { PageServerLoad } from './$types';

/**
 * A member who may not manage the agent is refused before the page renders:
 * it loads nothing SearchService would not refuse.
 */
export const load: PageServerLoad = async ({ parent }) => {
	const { can } = await parent();
	if (!can.manage) error(403, m.error_denied());
};
