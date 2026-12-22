import { redirect } from '@sveltejs/kit';
import { can } from '#lib/abilities.js';
import type { PageServerLoad } from './$types';

/** The first AI agent page the member may open, in the tabs' order. */
export const load: PageServerLoad = async ({ parent }) => {
	const { abilities } = await parent();
	if (can(abilities, 'ai_agent.spend_control')) redirect(307, '/admin/ai-agent/spend');
	if (can(abilities, 'ai_agent.manage')) redirect(307, '/admin/ai-agent/providers');
	redirect(307, '/admin/ai-agent/bug-reports');
};
