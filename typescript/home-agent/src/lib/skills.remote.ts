import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { SkillServiceDefinition } from 'app-protobuf/home_agent/api/skill';
import { m } from '#lib/paraglide/messages.js';
import { attempt, required } from '#lib/server/calls.js';
import { field } from '#lib/server/form.js';
import { skillForm, type SkillFormInput } from '#lib/server/skills.js';

/**
 * The member's own skills: instructions their agent loads when a task calls
 * for them, kept as /skills/<name>/SKILL.md.
 */

const skillService = () => getRequestEvent().locals.grpc.api(SkillServiceDefinition);

/** The skills, without their bodies. */
export const skillList = query(async () => {
	const { skills } = await required(skillService().listSkills({}));
	return skills.map(({ name, description, enabled }) => ({ name, description, enabled }));
});

/** Skill `name`. */
export const skill = query('unchecked', async (name: string) => {
	if (typeof name !== 'string') error(400, m.error_invalid());
	const { description, body, enabled } = await required(skillService().getSkill({ name }));
	return { name, description, body, enabled };
});

/** Add the skill, then open its page. */
export const createSkill = form('unchecked', async (data: SkillFormInput) => {
	const skill = skillForm(data);
	await attempt(() => skillService().saveSkill({ skill, create: true }));
	redirect(303, `/skills/${encodeURIComponent(skill.name)}`);
});

/** Replace the description, body and state of the skill its form names. */
export const updateSkill = form('unchecked', async (data: SkillFormInput) => {
	await attempt(() => skillService().saveSkill({ skill: skillForm(data), create: false }));
	return { done: 'skill_saved' as const };
});

/** Delete a listed skill, `deleteSkill.for(name)`. */
export const deleteSkill = form('unchecked', async (data: { id: string }) => {
	await attempt(() => skillService().deleteSkill({ name: field(data, 'id') }));
	return { done: 'skill_deleted' as const };
});

/** Delete the skill a page shows, `deleteOpenSkill.for(name)`, then go back to the list. */
export const deleteOpenSkill = form('unchecked', async (data: { id: string }) => {
	await attempt(() => skillService().deleteSkill({ name: field(data, 'id') }));
	redirect(303, '/skills');
});
