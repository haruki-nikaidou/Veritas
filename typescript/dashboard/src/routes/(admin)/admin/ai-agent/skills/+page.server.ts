import { error } from '@sveltejs/kit';
import { SkillServiceDefinition } from 'app-protobuf/ai_agent/api/skill';
import { can } from '#lib/abilities.js';
import { m } from '#lib/paraglide/messages.js';
import { attempt, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The skills an agent may load, without their bodies, streaming in after the
 * page. A member who may not manage them is refused before the page renders,
 * not in its list.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
	return {
		skills: required(locals.grpc.api(SkillServiceDefinition).listSkills({})).then(({ skills }) =>
			skills.map(({ id, name, description, enabled }) => ({ id, name, description, enabled }))
		)
	};
};

export const actions = {
	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(SkillServiceDefinition).deleteSkill({ id });
			return { done: 'skill_deleted' as const };
		});
	}
} satisfies Actions;
