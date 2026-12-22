import { error } from '@sveltejs/kit';
import { LibraryServiceDefinition } from 'app-protobuf/stream/api/library';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** A frame of an episode's video: served here, so that browsers keep it. Its id never changes its image. */
export const GET: RequestHandler = async ({ locals, params }) => {
	if (!UUID.test(params.thumbnail)) error(404, m.error_not_found());
	const { data } = await required(
		locals.grpc.api(LibraryServiceDefinition).getThumbnail({ thumbnailId: params.thumbnail })
	);
	return new Response(data.slice(), {
		headers: { 'content-type': 'image/jpeg', 'cache-control': 'private, max-age=31536000, immutable' }
	});
};
