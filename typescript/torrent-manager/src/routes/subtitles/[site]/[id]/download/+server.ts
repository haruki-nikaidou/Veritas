import { SiteSubtitleServiceDefinition } from 'app-protobuf/torrent/api/site_subtitle';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/** `name` as the `filename*` of a `Content-Disposition` (RFC 8187) takes it. */
function encoded(name: string): string {
	return encodeURIComponent(name).replace(/['()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
}

/** The file of a subtitle, an archive, once it is the site's turn: it only sends it to its member. */
export const GET: RequestHandler = async ({ locals, params }) => {
	const { filename, data } = await required(
		locals.grpc
			.api(SiteSubtitleServiceDefinition)
			.downloadSiteSubtitle({ site: params.site, subtitleId: params.id })
	);
	const name = filename || `${params.site}-subtitle-${params.id}`;
	return new Response(data.slice(), {
		headers: {
			'content-type': 'application/octet-stream',
			'content-disposition': `attachment; filename*=UTF-8''${encoded(name)}`,
			'cache-control': 'no-store'
		}
	});
};
