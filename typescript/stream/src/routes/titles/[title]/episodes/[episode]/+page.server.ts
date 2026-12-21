import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import type { PageServerLoad } from './$types';

/** An episode's page is for changing it: a member who may only watch has no business here. */
export const load: PageServerLoad = async ({ parent }) => {
	if (!(await parent()).can.manage) error(403, m.error_denied());
};
