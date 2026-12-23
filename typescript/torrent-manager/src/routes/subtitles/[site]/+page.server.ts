import { configuredSite } from '#lib/server/sites.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ locals, params }) => ({
	privateSite: await configuredSite(locals, params.site, (site) => site.offersSubtitles)
});
