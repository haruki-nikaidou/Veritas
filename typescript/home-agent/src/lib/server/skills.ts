import { checked, field } from '#lib/server/form.js';

/** The fields of a skill's form. */
export type SkillFormInput = { name: string; description: string; body: string; enabled: boolean };

/** The name, description, body and state of a skill's form; app-server checks them. */
export function skillForm(data: SkillFormInput) {
	return {
		name: field(data, 'name').trim(),
		description: field(data, 'description').trim(),
		body: field(data, 'body').trim(),
		enabled: checked(data, 'enabled')
	};
}
