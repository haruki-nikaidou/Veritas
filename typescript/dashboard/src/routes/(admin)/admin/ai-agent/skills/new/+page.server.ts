import { error } from '@sveltejs/kit';
import { can } from '#lib/abilities.js';
import { m } from '#lib/paraglide/messages.js';
import type { PageServerLoad } from './$types';

/**
 * A member who may not manage skills is refused before the form renders:
 * the page loads nothing that SkillService would refuse.
 */
export const load: PageServerLoad = async ({ parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
};
