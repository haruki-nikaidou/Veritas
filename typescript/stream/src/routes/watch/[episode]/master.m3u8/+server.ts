import { error } from '@sveltejs/kit';
import { PlaybackServiceDefinition } from 'app-protobuf/stream/api/playback';
import { required } from '#lib/server/calls.js';
import type { RequestHandler } from './$types';

/**
 * An episode's master playlist, listing the audio track at `?audio=`
 * (a position, 0 by default) and the other tracks of its codec. Its media
 * playlists are `tracks/<file>.m3u8` beside it.
 */
export const GET: RequestHandler = async ({ locals, params, url }) => {
	const audio = Number(url.searchParams.get('audio') ?? '0');
	if (!Number.isInteger(audio) || audio < 0) error(400, 'Bad request');
	const { text } = await required(
		locals.grpc.api(PlaybackServiceDefinition).getMasterPlaylist({ episodeId: params.episode, audio })
	);
	return new Response(text, {
		headers: { 'content-type': 'application/vnd.apple.mpegurl', 'cache-control': 'no-store' }
	});
};
