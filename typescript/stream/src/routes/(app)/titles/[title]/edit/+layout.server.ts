import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import type { LayoutServerLoad } from './$types';

/** These pages are for changing a title and its episodes: a member who may only watch has no business here. */
export const load: LayoutServerLoad = async ({ parent }) => {
	if (!(await parent()).can.manage) error(403, m.error_denied());
};
