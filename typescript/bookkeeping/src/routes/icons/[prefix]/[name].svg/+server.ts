import { error } from '@sveltejs/kit';
import { iconSvg } from '#lib/server/icons.js';
import type { RequestHandler } from './$types';

/** An icon of a bundled set; an icon never changes, so the browser keeps it. */
export const GET: RequestHandler = ({ params }) => {
	const svg = iconSvg(params.prefix, params.name);
	if (svg === null) error(404);
	return new Response(svg, {
		headers: {
			'content-type': 'image/svg+xml',
			'cache-control': 'private, max-age=31536000, immutable'
		}
	});
};
