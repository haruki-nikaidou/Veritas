import { m } from '#lib/paraglide/messages.js';

/** What the signed-in member may do beyond watching (`stream.base`): it shapes the pages only. */
export type Can = { manage: boolean };

/** The largest video a browser may upload: `MAX_UPLOAD_BYTES` in `modules/stream/src/model/mod.rs`. */
export const MAX_UPLOAD_BYTES = 512 * 1024 * 1024;

/** The largest subtitle file: `MAX_SUBTITLE_BYTES` in `modules/stream/src/model/mod.rs`. */
export const MAX_SUBTITLE_BYTES = 2 * 1024 * 1024;

/** Whether an episode has a video: none, one on its way, or one to watch. */
export type VideoView = 'none' | 'processing' | 'ready';

export interface TitleView {
	id: string;
	name: string;
}

export interface EpisodeView {
	id: string;
	titleId: string;
	number: number;
	name: string;
	video: VideoView;
	/** The video's length; 0 without a ready one. */
	durationMs: number;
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
}

export interface ChapterView {
	startMs: number;
	title: string;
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
