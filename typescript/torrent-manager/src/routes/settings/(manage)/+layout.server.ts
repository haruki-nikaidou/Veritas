import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import type { LayoutServerLoad } from './$types';

/** Everything here changes settings, so it is only for a member who may. */
export const load: LayoutServerLoad = async ({ parent }) => {
	const { can } = await parent();
	if (!can.manage) error(403, m.error_denied());
};
