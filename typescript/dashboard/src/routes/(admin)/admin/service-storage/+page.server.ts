import { redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';

/** The first storage page, in the tabs' order: the limits. */
export const load: PageServerLoad = async () => {
	redirect(307, '/admin/service-storage/limits');
};
