import { redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';

/**
 * Switch everyone's books on (`all=1`) or off, and go back to the page the
 * member switched them on. The pages ask for `all` only when the member holds
 * `bookkeeping.spend_control`, and the RPCs check it again.
 */
export const POST: RequestHandler = async ({ request, cookies, url }) => {
	const all = (await request.formData()).get('all') === '1';
	const options = { path: '/', httpOnly: true, sameSite: 'lax', secure: url.protocol === 'https:' } as const;
	if (all) cookies.set('bookkeeping_all', '1', options);
	else cookies.delete('bookkeeping_all', options);

	let back = '/';
	const referer = request.headers.get('referer');
	if (referer !== null && URL.canParse(referer)) {
		const from = new URL(referer);
		if (from.origin === url.origin) back = from.pathname + from.search;
	}
	redirect(303, back);
};
