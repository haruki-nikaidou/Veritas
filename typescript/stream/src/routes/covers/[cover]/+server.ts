import { error } from '@sveltejs/kit';
import { LibraryServiceDefinition } from 'app-protobuf/stream/api/library';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** A title's cover: served here, so that browsers keep it. A cover's id never changes its image. */
export const GET: RequestHandler = async ({ locals, params }) => {
	if (!UUID.test(params.cover)) error(404, m.error_not_found());
	const { contentType, data } = await required(
		locals.grpc.api(LibraryServiceDefinition).getCover({ coverId: params.cover })
	);
	return new Response(data.slice(), {
		headers: { 'content-type': contentType, 'cache-control': 'private, max-age=31536000, immutable' }
	});
};
