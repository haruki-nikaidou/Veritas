import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { resolve } from '$app/paths';
import { LibraryServiceDefinition } from 'app-protobuf/stream/api/library';
import { PlaybackServiceDefinition } from 'app-protobuf/stream/api/playback';
import { ClientError, Status } from 'grpc-client';
import { attempt, raise, required } from '#lib/server/calls.js';
import { count, field, fileOf, refuse } from '#lib/server/form.js';
import {
	audioView,
	chapterView,
	episodeView,
	present,
	subtitleView,
	titleView
} from '#lib/server/views.js';
import {
	MAX_SUBTITLE_BYTES,
	type AudioTrackView,
	type ChapterView,
	type EpisodeView,
	type SubtitleView,
	type TitleView
} from '#lib/stream.js';

/**
 * The library: titles, their episodes and the episodes' subtitles, and what
 * the player needs. Watching takes `stream.base`, every change
 * `stream.manage`; LibraryService and PlaybackService check each call.
 */

const library = () => getRequestEvent().locals.grpc.api(LibraryServiceDefinition);

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** The id a query was called with; anything else is a bad request. */
function idOf(arg: unknown): string {
	if (typeof arg !== 'string' || !UUID.test(arg)) error(400, 'Bad request');
	return arg;
}

/** The highest episode number and the longest name app-server takes (`stream.episode`). */
const MAX_EPISODE_NUMBER = 9999;

/** Every title, by name. */
export const titles = query(async (): Promise<TitleView[]> => {
	const { titles } = await required(library().listTitles({}));
	return titles.map(titleView);
});

/** A title and its episodes, by number. */
export const title = query(
	'unchecked',
	async (id: string): Promise<{ title: TitleView; episodes: EpisodeView[] }> => {
		const reply = await required(library().getTitle({ id: idOf(id) }));
		return { title: titleView(present(reply.title)), episodes: reply.episodes.map(episodeView) };
	}
);

/** An episode, its title and its subtitles. */
export const episode = query(
	'unchecked',
	async (id: string): Promise<{ title: TitleView; episode: EpisodeView; subtitles: SubtitleView[] }> => {
		const reply = await required(library().getEpisode({ id: idOf(id) }));
		return {
			title: titleView(present(reply.title)),
			episode: episodeView(present(reply.episode)),
			subtitles: reply.subtitles.map(subtitleView)
		};
	}
);

/** What the player needs; `null` while the episode has no video to watch. */
export const playback = query(
	'unchecked',
	async (
		episodeId: string
	): Promise<{
		title: TitleView;
		episode: EpisodeView;
		audio: AudioTrackView[];
		subtitles: SubtitleView[];
		chapters: ChapterView[];
	} | null> => {
		let reply;
		try {
			reply = await getRequestEvent()
				.locals.grpc.api(PlaybackServiceDefinition)
				.getPlayback({ episodeId: idOf(episodeId) });
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.FAILED_PRECONDITION && e.details === 'no_video') return null;
			raise(e);
		}
		return {
			title: titleView(present(reply.title)),
			episode: episodeView(present(reply.episode)),
			audio: reply.audio.map(audioView),
			subtitles: reply.subtitles.map(subtitleView),
			chapters: reply.chapters.map(chapterView)
		};
	}
);

export const createTitle = form('unchecked', async (data: { name: string }) => {
	const created = await attempt(() => library().createTitle({ name: field(data, 'name').trim() }));
	return { done: 'title_created' as const, id: created.id };
});

export const renameTitle = form('unchecked', async (data: { id: string; name: string }) => {
	await attempt(() => library().renameTitle({ id: field(data, 'id'), name: field(data, 'name').trim() }));
	return { done: 'title_renamed' as const };
});

/** Delete a title with its episodes, their videos and subtitles; then the library shows. */
export const deleteTitle = form('unchecked', async (data: { id: string }) => {
	await attempt(() => library().deleteTitle({ id: field(data, 'id') }));
	redirect(303, resolve('/'));
});

export const createEpisode = form('unchecked', async (data: { title_id: string; number: number; name: string }) => {
	await attempt(() =>
		library().createEpisode({
			titleId: field(data, 'title_id'),
			number: count(data, 'number', MAX_EPISODE_NUMBER),
			name: field(data, 'name').trim()
		})
	);
	return { done: 'episode_created' as const };
});

export const updateEpisode = form('unchecked', async (data: { id: string; number: number; name: string }) => {
	await attempt(() =>
		library().updateEpisode({
			id: field(data, 'id'),
			number: count(data, 'number', MAX_EPISODE_NUMBER),
			name: field(data, 'name').trim()
		})
	);
	return { done: 'episode_updated' as const };
});

/** Delete an episode with its video and subtitles; then its title shows. */
export const deleteEpisode = form('unchecked', async (data: { id: string; title_id: string }) => {
	await attempt(() => library().deleteEpisode({ id: field(data, 'id') }));
	redirect(303, resolve('/titles/[title]', { title: field(data, 'title_id') }));
});

/** Remove an episode's ready video, so that another can be submitted. */
export const removeVideo = form('unchecked', async (data: { episode_id: string }) => {
	await attempt(() => library().removeVideo({ episodeId: field(data, 'episode_id') }));
	return { done: 'video_removed' as const };
});

/** Add a WebVTT or ASS file as one of an episode's subtitles; app-server stores it as WebVTT. */
export const addSubtitle = form(
	'unchecked',
	async (data: { episode_id: string; file: File; language: string; label: string }) => {
		const file = fileOf(data, 'file');
		if (file === null) refuse({ error: 'invalid' });
		if (file.size > MAX_SUBTITLE_BYTES) refuse({ error: 'refused', detail: 'too_large' });
		const subtitle = await attempt(async () =>
			library().addSubtitle({
				episodeId: field(data, 'episode_id'),
				language: field(data, 'language').trim(),
				label: field(data, 'label').trim(),
				filename: file.name,
				data: new Uint8Array(await file.arrayBuffer())
			})
		);
		return { done: 'subtitle_added' as const, id: subtitle.id };
	}
);

/** Delete a subtitle, `deleteSubtitle.for(id)`. */
export const deleteSubtitle = form('unchecked', async (data: { id: string }) => {
	await attempt(() => library().deleteSubtitle({ id: field(data, 'id') }));
	return { done: 'subtitle_deleted' as const };
});
