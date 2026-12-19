import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { SkillServiceDefinition } from 'app-protobuf/ai_agent/api/skill';
import { m } from '#lib/paraglide/messages.js';
import { attempt, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';
import { skillForm, type SkillFormInput } from '#lib/server/skills.js';

/**
 * The skills an agent may load, for the admin console's skill pages.
 * SkillService takes `ai_agent.manage` for every call, so a member without
 * it is refused the pages.
 */

const skills = () => getRequestEvent().locals.grpc.api(SkillServiceDefinition);

/** The skills, without their bodies. */
export const aiSkills = query(async () => {
	const { skills: list } = await required(skills().listSkills({}));
	return list.map(({ id, name, description, enabled }) => ({ id, name, description, enabled }));
});

/** Skill `id`, found in the list: SkillService has no call for one skill. */
export const aiSkill = query('unchecked', async (id: string) => {
	if (typeof id !== 'string') error(400, 'Bad request');
	const { skills: list } = await required(skills().listSkills({}));
	const skill = list.find((candidate) => candidate.id === id);
	if (skill === undefined) error(404, m.error_not_found());
	return {
		id: skill.id,
		name: skill.name,
		description: skill.description,
		body: skill.body,
		enabled: skill.enabled,
		updatedAt: skill.updatedAt ?? null
	};
});

/** Add the skill, then open its page. */
export const createSkill = form('unchecked', async (data: SkillFormInput) => {
	let id: string;
	try {
		({ id } = await skills().createSkill(skillForm(data)));
	} catch (e) {
		refusedForm(e);
	}
	redirect(303, `/admin/ai-agent/skills/${id}`);
});

/** Replace the name, description, body and state of skill `updateSkill.for(id)`. */
export const updateSkill = form('unchecked', async (data: SkillFormInput & { id: string }) => {
	try {
		await skills().updateSkill({ id: field(data, 'id'), ...skillForm(data) });
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'saved' as const };
});

/** Delete a listed skill, `deleteSkill.for(id)`. */
export const deleteSkill = form('unchecked', async (data: { id: string }) => {
	await attempt(() => skills().deleteSkill({ id: field(data, 'id') }));
	return { done: 'skill_deleted' as const };
});

/** Delete the skill a page shows, `deleteOpenSkill.for(id)`, then go back to the list. */
export const deleteOpenSkill = form('unchecked', async (data: { id: string }) => {
	await attempt(() => skills().deleteSkill({ id: field(data, 'id') }));
	redirect(303, '/admin/ai-agent/skills');
});
