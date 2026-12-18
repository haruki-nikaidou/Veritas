import { redirect } from '@sveltejs/kit';
import { endSession } from '#lib/server/session.js';
import type { RequestHandler } from './$types';

/** Sign out, and go to the dashboard's sign-in page. */
export const POST: RequestHandler = async ({ locals, cookies }) => {
	await endSession(locals, cookies);
	const { webOrigin } = locals.site;
	redirect(303, `${webOrigin}/sign-in`, { external: [webOrigin] });
};
