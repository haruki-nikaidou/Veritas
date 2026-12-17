import { redirect } from '@sveltejs/kit';
import { can } from '#lib/abilities.js';
import type { PageServerLoad } from './$types';

/**
 * The first AI agent page the member may open, in the sidebar's order:
 * spending, unless they may only manage the agent.
 */
export const load: PageServerLoad = async ({ parent }) => {
	const { abilities } = await parent();
	const manageOnly = can(abilities, 'ai_agent.manage') && !can(abilities, 'ai_agent.spend_control');
	redirect(307, manageOnly ? '/admin/ai-agent/providers' : '/admin/ai-agent/spend');
};
