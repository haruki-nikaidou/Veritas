import { requireAdd } from '#lib/server/sites.js';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = async ({ parent }) => requireAdd((await parent()).can);
