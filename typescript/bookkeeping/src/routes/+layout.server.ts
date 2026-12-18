import { error } from '@sveltejs/kit';
import { m } from '#lib/paraglide/messages.js';
import { access } from '#lib/server/access.js';
import { PLATFORMS } from '#lib/server/platforms.js';
import type { LayoutServerLoad } from './$types';

/**
 * `bookkeeping.base` is the door to the whole application: without it there
 * is no page. `can` only hides what the member may not do; `all` is the
 * switch to everyone's books, which only a spend-control holder has.
 */
export const load: LayoutServerLoad = async ({ locals, cookies }) => {
	const { base, ...can } = await access(locals);
	if (!base) error(403, m.no_access());
	return {
		site: { name: locals.site.siteName, webOrigin: locals.site.webOrigin },
		memberName: locals.member.displayName || locals.member.username || '',
		memberId: locals.member.id,
		memberAvatar: locals.member.avatarUrl ?? null,
		can,
		all: can.control && cookies.get('bookkeeping_all') === '1',
		platforms: PLATFORMS
	};
};
