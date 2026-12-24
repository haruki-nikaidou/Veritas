import { m } from '#lib/paraglide/messages.js';

/** What the signed-in member may do beyond watching (`stream.base`): it shapes the pages only. */
export type Can = { manage: boolean };

/** The largest video a browser may upload: `MAX_UPLOAD_BYTES` in `modules/stream/src/model/mod.rs`. */
export const MAX_UPLOAD_BYTES = 512 * 1024 * 1024;

/** The largest subtitle file: `MAX_SUBTITLE_BYTES` in `modules/stream/src/model/mod.rs`. */
export const MAX_SUBTITLE_BYTES = 2 * 1024 * 1024;

/** The largest cover: `MAX_COVER_BYTES` in `modules/stream/src/services/cover.rs`. */
export const MAX_COVER_BYTES = 2 * 1024 * 1024;

/** Whether an episode has a video: none, one on its way, or one to watch. */
export type VideoView = 'none' | 'processing' | 'ready';

export interface TitleView {
	id: string;
	name: string;
	/** Empty when unknown, as `synopsis`. */
	originalName: string;
	synopsis: string;
	year: number | null;
	/** Empty for none. */
	category: string;
	tags: string[];
	/** The cover at `/covers/<id>`: an id never changes its image. */
	coverId: string | null;
}

export interface EpisodeView {
	id: string;
	titleId: string;
	number: number;
	name: string;
	video: VideoView;
	/** The video's length; 0 without a ready one. */
	durationMs: number;
	/** A frame of the video at `/thumbnails/<id>`: an id never changes its image. */
	thumbnailId: string | null;
}

export interface SubtitleView {
	id: string;
	language: string;
	label: string;
}

export interface AudioTrackView {
	/** The track's position among the file's audio tracks, from 0: how the playlists name it. */
	position: number;
	/** The codec's name in ffprobe's words: `flac`, `aac` or `opus`. */
	codec: string;
	/** What the audio menu shows. */
	label: string;
	language: string;
	channels: number;
	/** The track's average rate. */
	bitsPerSecond: number;
}

/** An episode's video track, as the player needs it. */
export interface VideoTrackView {
	/** The track's average rate. */
	bitsPerSecond: number;
}

export interface ChapterView {
	startMs: number;
	title: string;
}

/** How far the member is in an episode they opened. */
export interface WatchedView {
	episodeId: string;
	positionMs: number;
	durationMs: number;
	/** Watched to the end. */
	finished: boolean;
}

/** Where the member goes on in a title: an episode, at 0 when not started. */
export interface ResumeView {
	episodeId: string;
	positionMs: number;
}

/** A title the member is watching, and where they go on. */
export interface ContinueView {
	title: TitleView;
	episodeId: string;
	episodeNumber: number;
	episodeName: string;
	positionMs: number;
	durationMs: number;
	/** As `EpisodeView.thumbnailId`. */
	thumbnailId: string | null;
}

/** A title the member watched, with the episode they watched last. */
export interface HistoryEntryView {
	title: TitleView;
	episodeId: string;
	episodeNumber: number;
	episodeName: string;
	/** How many of the title's episodes they opened. */
	episodesWatched: number;
	/** As an ISO 8601 string. */
	watchedAt: string;
}

/** Where metadata comes from. */
export type ProviderView = 'anidb' | 'tmdb';

/** The providers' names, which no language translates. */
export const PROVIDER_NAMES: Record<ProviderView, string> = { anidb: 'AniDB', tmdb: 'TMDB' };

/** Whether a title is linked to a provider's entry (`MatchState` in `proto/stream/api/metadata.proto`). */
export type MatchStateView = 'pending' | 'matched' | 'unmatched' | 'manual';

export interface TitleMatchView {
	state: MatchStateView;
	/** `null` unless matched; the rest is then empty. */
	provider: ProviderView | null;
	reference: string;
	suggestedCategory: string;
	suggestedTags: string[];
}

/** An entry a search at a provider found. */
export interface CandidateView {
	reference: string;
	name: string;
	originalName: string;
	year: number | null;
	/** `anime`, `tv` or `movie`. */
	kind: string;
}

/** The metadata providers' settings, without TMDB's token. */
export interface MetadataApiView {
	/** Empty: AniDB is off. */
	anidbClient: string;
	anidbClientVersion: number;
	/** When AniDB's title list was last loaded, as an ISO 8601 string. */
	anidbTitlesLoadedAt: string | null;
	tmdbConfigured: boolean;
	language: string;
}

export type SubmissionStateView = 'receiving' | 'queued' | 'packaging' | 'ready' | 'refused' | 'failed';

export interface SubmissionView {
	id: string;
	episodeId: string;
	titleName: string;
	episodeNumber: number;
	source: 'grant' | 'upload';
	state: SubmissionStateView;
	sizeBytes: number;
	receivedBytes: number;
	progress: string;
	/** The refusal's code (`video_codec`, …) while refused, else `null`. */
	refusal: string | null;
	refusalDetail: string;
	/** The failure's code (`agent_lost`, …) while failed, else `null`. */
	failure: string | null;
	/** When it was submitted, as an ISO 8601 string. */
	createdAt: string;
}

/** An audio track's label: its name, else its language, else its number; then its codec. */
export function audioLabel(track: { position: number; codec: string; name: string; language: string }): string {
	const base = track.name || track.language || m.audio_track({ number: track.position + 1 });
	return `${base} (${track.codec.toUpperCase()})`;
}

/** What an episode is called where its title is not shown: `Episode 3 · The Scales`. */
export function episodeLine(number: number, name: string): string {
	const label = m.episode_label({ number });
	return name ? `${label} · ${name}` : label;
}

/** A match state in a word or two, for a badge. */
export function matchStateLabel(state: MatchStateView): string {
	switch (state) {
		case 'pending':
			return m.match_state_pending();
		case 'matched':
			return m.match_state_matched();
		case 'unmatched':
			return m.match_state_unmatched();
		case 'manual':
			return m.match_state_manual();
	}
}

/** Why a submission was refused, from its code and detail. */
export function refusalSentence(code: string, detail: string): string {
	switch (code) {
		case 'container':
			return m.refusal_container();
		case 'unreadable':
			return m.refusal_unreadable();
		case 'no_video':
			return m.refusal_no_video();
		case 'many_videos':
			return m.refusal_many_videos({ detail });
		case 'video_codec':
			return m.refusal_video_codec({ detail });
		case 'no_audio':
			return m.refusal_no_audio();
		case 'too_many_audio':
			return m.refusal_too_many_audio({ detail });
		case 'audio_codec':
			return m.refusal_audio_codec({ detail });
		case 'key_frames':
			return m.refusal_key_frames({ detail });
		case 'not_splittable':
			return m.refusal_not_splittable();
		default:
			return m.refusal_unknown();
	}
}

/** Why a submission failed, from its code. */
export function failureSentence(code: string): string {
	switch (code) {
		case 'receive':
			return m.failure_receive();
		case 'server_lost':
			return m.failure_server_lost();
		case 'agent_lost':
			return m.failure_agent_lost();
		case 'source_missing':
			return m.failure_source_missing();
		case 'upload':
			return m.failure_upload();
		case 'agent':
			return m.failure_agent();
		default:
			return m.failure_unknown();
	}
}

/** A length of time as `H:MM:SS`, or `M:SS` under an hour. */
export function formatDuration(ms: number): string {
	const total = Math.floor(ms / 1000);
	const hours = Math.floor(total / 3600);
	const minutes = Math.floor((total % 3600) / 60);
	const seconds = String(total % 60).padStart(2, '0');
	return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${seconds}` : `${minutes}:${seconds}`;
}

/** A byte count in binary units, e.g. `1.5 GiB`. */
export function formatBytes(bytes: number): string {
	const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
	let value = bytes;
	let unit = 0;
	while (value >= 1024 && unit < units.length - 1) {
		value /= 1024;
		unit += 1;
	}
	return unit === 0 ? `${value} B` : `${value.toFixed(1)} ${units[unit]}`;
}
