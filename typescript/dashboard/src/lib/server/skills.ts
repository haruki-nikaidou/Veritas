import { field } from '#lib/server/sign-in.js';

/** The name, description, body and state of a skill's form; app-server checks them. */
export function skillForm(data: FormData) {
	return {
		name: field(data, 'name').trim(),
		description: field(data, 'description').trim(),
		body: field(data, 'body').trim(),
		enabled: data.has('enabled')
	};
}
