import { PlaybackServiceDefinition } from 'app-protobuf/stream/api/playback';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/** A subtitle as WebVTT: served here, so that the player's `<track>` is same-origin. */
export const GET: RequestHandler = async ({ locals, params }) => {
	const { vtt } = await required(
		locals.grpc.api(PlaybackServiceDefinition).getSubtitle({ subtitleId: params.subtitle })
	);
	return new Response(vtt, {
		headers: { 'content-type': 'text/vtt; charset=utf-8', 'cache-control': 'no-store' }
	});
};
