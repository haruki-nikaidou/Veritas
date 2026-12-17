import { error } from '@sveltejs/kit';
import { SkillServiceDefinition } from 'app-protobuf/ai_agent/api/skill';
import { can } from '#lib/abilities.js';
import { attempt, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import { m } from '#lib/paraglide/messages.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The skills an agent may load, streaming in after the page. A member who
 * may not manage them is refused before the page renders, not in its list.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
	return {
		skills: required(locals.grpc.api(SkillServiceDefinition).listSkills({})).then(({ skills }) =>
			skills.map(({ id, name, description, body, enabled, updatedAt }) => ({
				id,
				name,
				description,
				body,
				enabled,
				updatedAt: updatedAt ?? null
			}))
		)
	};
};

/** A skill's fields from a form. */
function skillOf(data: FormData) {
	return {
		name: field(data, 'name').trim(),
		description: field(data, 'description').trim(),
		body: field(data, 'body').trim(),
		enabled: data.has('enabled')
	};
}

export const actions = {
	create: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(SkillServiceDefinition).createSkill(skillOf(data));
			return { done: 'skill_created' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	update: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(SkillServiceDefinition).updateSkill({ id: field(data, 'id'), ...skillOf(data) });
			return { done: 'skill_updated' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(SkillServiceDefinition).deleteSkill({ id });
			return { done: 'skill_deleted' as const };
		});
	}
} satisfies Actions;
