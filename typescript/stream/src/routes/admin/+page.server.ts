import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import type { PageServerLoad } from './$types';

/** Administration opens on the queue. */
export const load: PageServerLoad = async ({ parent }) => {
	// The guard first: a member without access is told so here.
	await parent();
	redirect(307, resolve('/admin/queue'));
};
