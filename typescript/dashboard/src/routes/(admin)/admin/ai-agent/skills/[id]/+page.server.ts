import { error, redirect } from '@sveltejs/kit';
import { SkillServiceDefinition } from 'app-protobuf/ai_agent/api/skill';
import { can } from '#lib/abilities.js';
import { m } from '#lib/paraglide/messages.js';
import { refused, refusedForm, required } from '#lib/server/admin.js';
import { skillForm } from '#lib/server/skills.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * A skill, found in the list: SkillService has no call for one skill. A
 * member who may not manage skills is refused before the page renders.
 */
export const load: PageServerLoad = async ({ locals, params, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
	const { skills } = await required(locals.grpc.api(SkillServiceDefinition).listSkills({}));
	const skill = skills.find((candidate) => candidate.id === params.id);
	if (skill === undefined) error(404, m.error_not_found());
	return {
		skill: {
			id: skill.id,
			name: skill.name,
			description: skill.description,
			body: skill.body,
			enabled: skill.enabled,
			updatedAt: skill.updatedAt ?? null
		}
	};
};

export const actions = {
	update: async ({ locals, params, request }) => {
		try {
			await locals.grpc
				.api(SkillServiceDefinition)
				.updateSkill({ id: params.id, ...skillForm(await request.formData()) });
			return { done: 'saved' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	delete: async ({ locals, params }) => {
		try {
			await locals.grpc.api(SkillServiceDefinition).deleteSkill({ id: params.id });
		} catch (e) {
			return refused(e);
		}
		redirect(303, '/admin/ai-agent/skills');
	}
} satisfies Actions;
