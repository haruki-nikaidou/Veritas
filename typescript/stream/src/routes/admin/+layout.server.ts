import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import type { LayoutServerLoad } from './$types';

/** Administration is for the members who manage the platform. */
export const load: LayoutServerLoad = async ({ parent }) => {
	if (!(await parent()).can.manage) error(403, m.error_denied());
};
