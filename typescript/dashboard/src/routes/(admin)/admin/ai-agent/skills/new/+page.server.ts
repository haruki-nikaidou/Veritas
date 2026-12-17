import { error, redirect } from '@sveltejs/kit';
import { SkillServiceDefinition } from 'app-protobuf/ai_agent/api/skill';
import { can } from '#lib/abilities.js';
import { m } from '#lib/paraglide/messages.js';
import { refusedForm } from '#lib/server/admin.js';
import { skillForm } from '#lib/server/skills.js';
import type { Actions, PageServerLoad } from './$types';

/** A member who may not manage skills is refused before the form renders. */
export const load: PageServerLoad = async ({ parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
};

export const actions = {
	/** Add the skill, then open its page. */
	create: async ({ locals, request }) => {
		let id: string;
		try {
			({ id } = await locals.grpc.api(SkillServiceDefinition).createSkill(skillForm(await request.formData())));
		} catch (e) {
			return refusedForm(e);
		}
		redirect(303, `/admin/ai-agent/skills/${id}`);
	}
} satisfies Actions;
