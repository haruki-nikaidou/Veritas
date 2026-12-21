import { PlaybackServiceDefinition } from 'app-protobuf/stream/api/playback';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/** A track's media playlist (`video`, `audio-<position>`), its media a signed URL of the platform bucket. */
export const GET: RequestHandler = async ({ locals, params }) => {
	const { text } = await required(
		locals.grpc.api(PlaybackServiceDefinition).getMediaPlaylist({ episodeId: params.episode, track: params.track })
	);
	return new Response(text, {
		headers: { 'content-type': 'application/vnd.apple.mpegurl', 'cache-control': 'no-store' }
	});
};
