import { redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';

/** Scheduled opens on its first tab. */
export const load: PageServerLoad = () => redirect(307, '/scheduled/bills');
