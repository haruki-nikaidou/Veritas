import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import type { PageServerLoad } from './$types';

/** Settings has no page of its own: go to the first one the member may open. */
export const load: PageServerLoad = async ({ parent }) => {
	const { can } = await parent();
	redirect(
		307,
		can.manage ? resolve('/settings/(manage)/[tab=preferences]', { tab: 'downloads' }) : resolve('/settings/metadata')
	);
};
