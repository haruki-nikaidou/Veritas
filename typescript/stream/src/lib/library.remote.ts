import { error, redirect } from '@sveltejs/kit';
import { command, form, getRequestEvent, query } from '$app/server';
import { resolve } from '$app/paths';
import { LibraryServiceDefinition } from 'app-protobuf/stream/api/library';
import { PlaybackServiceDefinition } from 'app-protobuf/stream/api/playback';
import { ClientError, Status } from 'grpc-client';
import { attempt, raise, required } from '#lib/server/calls.js';
import { count, field, fileOf, optionalCount, refuse } from '#lib/server/form.js';
import {
	audioView,
	chapterView,
	episodeView,
	present,
	subtitleView,
	titleView,
	videoTrackView,
	watchedView
} from '#lib/server/views.js';
import {
	MAX_COVER_BYTES,
	MAX_SUBTITLE_BYTES,
	type AudioTrackView,
	type ChapterView,
	type EpisodeView,
	type ResumeView,
	type SubtitleView,
	type TitleView,
	type VideoTrackView,
	type WatchedView
} from '#lib/stream.js';

/**
 * The library: titles with their covers, their episodes and the episodes'
 * subtitles, what the player needs and how far the member is. Watching takes
 * `stream.base`, every change `stream.manage`; LibraryService and
 * PlaybackService check each call.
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
/** The latest year app-server takes (`stream.title`). */
const MAX_YEAR = 2200;

/** Every title, by name. */
export const titles = query(async (): Promise<TitleView[]> => {
	const { titles } = await required(library().listTitles({}));
	return titles.map(titleView);
});

/** A title and its episodes, by number, with how far the member is in them and where they go on. */
export const title = query(
	'unchecked',
	async (
		id: string
	): Promise<{ title: TitleView; episodes: EpisodeView[]; watched: WatchedView[]; resume: ResumeView | null }> => {
		const reply = await required(library().getTitle({ id: idOf(id) }));
		return {
			title: titleView(present(reply.title)),
			episodes: reply.episodes.map(episodeView),
			watched: reply.watched.map(watchedView),
			resume: reply.resume
				? { episodeId: reply.resume.episodeId, positionMs: Number(reply.resume.positionMs) }
				: null
		};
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
		video: VideoTrackView;
		audio: AudioTrackView[];
		subtitles: SubtitleView[];
		chapters: ChapterView[];
		/** Where the member stopped; 0 at the start. */
		resumeMs: number;
		/** The next episode, by number, that can be watched. */
		next: EpisodeView | null;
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
		const title = present(reply.title);
		const playing = present(reply.episode);
		const { episodes } = await required(library().getTitle({ id: title.id }));
		// They come by number.
		const next = episodes.map(episodeView).find(({ number, video }) => video === 'ready' && number > playing.number);
		return {
			title: titleView(title),
			episode: episodeView(playing),
			video: videoTrackView(present(reply.video)),
			audio: reply.audio.map(audioView),
			subtitles: reply.subtitles.map(subtitleView),
			chapters: reply.chapters.map(chapterView),
			resumeMs: Number(reply.resumeMs),
			next: next ?? null
		};
	}
);

/** Record where the member is in an episode, from the player. */
export const reportPosition = command(
	'unchecked',
	async ({ episodeId, positionMs }: { episodeId: string; positionMs: number }) => {
		if (!Number.isSafeInteger(positionMs)) error(400, 'Bad request');
		await required(
			getRequestEvent()
				.locals.grpc.api(PlaybackServiceDefinition)
				.reportPosition({ episodeId: idOf(episodeId), positionMs: BigInt(positionMs) })
		);
	}
);

/** Add a title; then its edit page shows. */
export const createTitle = form('unchecked', async (data: { name: string }) => {
	const created = await attempt(() => library().createTitle({ name: field(data, 'name').trim() }));
	redirect(303, resolve('/(app)/titles/[title]/edit', { title: created.id }));
});

/** Save a title's details, `updateTitle.for(id)`; `tags` is one text, separated by commas. */
export const updateTitle = form(
	'unchecked',
	async (data: {
		id: string;
		name: string;
		original_name: string;
		year?: number;
		category: string;
		tags: string;
		synopsis: string;
	}) => {
		await attempt(() =>
			library().updateTitle({
				id: field(data, 'id'),
				name: field(data, 'name').trim(),
				originalName: field(data, 'original_name').trim(),
				year: optionalCount(data, 'year', MAX_YEAR) ?? 0,
				category: field(data, 'category').trim(),
				tags: field(data, 'tags')
					.split(',')
					.map((tag) => tag.trim())
					.filter((tag) => tag !== ''),
				synopsis: field(data, 'synopsis').trim()
			})
		);
		return { done: 'title_updated' as const };
	}
);

/** Set a title's cover, replacing the one it has. */
export const setCover = form('unchecked', async (data: { title_id: string; file: File }) => {
	const file = fileOf(data, 'file');
	if (file === null) refuse({ error: 'invalid' });
	if (file.size > MAX_COVER_BYTES) refuse({ error: 'refused', detail: 'too_large' });
	await attempt(async () =>
		library().setCover({ titleId: field(data, 'title_id'), data: new Uint8Array(await file.arrayBuffer()) })
	);
	return { done: 'cover_saved' as const };
});

export const removeCover = form('unchecked', async (data: { title_id: string }) => {
	await attempt(() => library().removeCover({ titleId: field(data, 'title_id') }));
	return { done: 'cover_removed' as const };
});

/** Delete a title with its episodes, their videos and subtitles; then the library shows. */
export const deleteTitle = form('unchecked', async (data: { id: string }) => {
	await attempt(() => library().deleteTitle({ id: field(data, 'id') }));
	redirect(303, resolve('/(app)/library'));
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
	redirect(303, resolve('/(app)/titles/[title]/edit', { title: field(data, 'title_id') }));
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
