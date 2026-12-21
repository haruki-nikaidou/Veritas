/** app-server's messages (`app.stream.api`) as the views the pages take (`#lib/stream.js`). */
import {
	Failure,
	Refusal,
	SubmissionSource,
	SubmissionState,
	VideoState,
	type Chapter,
	type Episode,
	type Submission,
	type Subtitle,
	type Title,
	type Track
} from 'app-protobuf/stream/api/common';
import { error } from '@sveltejs/kit';
import {
	audioLabel,
	type AudioTrackView,
	type ChapterView,
	type EpisodeView,
	type SubmissionStateView,
	type SubmissionView,
	type SubtitleView,
	type TitleView,
	type VideoView
} from '#lib/stream.js';

/** A message field app-server always sets; its absence is app-server's fault. */
export function present<T>(value: T | undefined): T {
	if (value === undefined) error(502, 'app-server answered without a required field');
	return value;
}

export function titleView({ id, name }: Title): TitleView {
	return { id, name };
}

const VIDEO: Record<VideoState, VideoView> = {
	[VideoState.UNSPECIFIED]: 'none',
	[VideoState.UNRECOGNIZED]: 'none',
	[VideoState.NONE]: 'none',
	[VideoState.PROCESSING]: 'processing',
	[VideoState.READY]: 'ready'
};

export function episodeView(episode: Episode): EpisodeView {
	return {
		id: episode.id,
		titleId: episode.titleId,
		number: episode.number,
		name: episode.name,
		video: VIDEO[episode.video],
		durationMs: Number(episode.durationMs)
	};
}

export function subtitleView({ id, language, label }: Subtitle): SubtitleView {
	return { id, language, label };
}

export function audioView(track: Track): AudioTrackView {
	return {
		position: track.position,
		codec: track.codec,
		label: audioLabel(track),
		language: track.language,
		channels: track.channels
	};
}

export function chapterView({ startMs, title }: Chapter): ChapterView {
	return { startMs: Number(startMs), title };
}

const STATE: Record<SubmissionState, SubmissionStateView> = {
	[SubmissionState.UNSPECIFIED]: 'failed',
	[SubmissionState.UNRECOGNIZED]: 'failed',
	[SubmissionState.RECEIVING]: 'receiving',
	[SubmissionState.QUEUED]: 'queued',
	[SubmissionState.PACKAGING]: 'packaging',
	[SubmissionState.READY]: 'ready',
	[SubmissionState.REFUSED]: 'refused',
	[SubmissionState.FAILED]: 'failed'
};

/** An enum value's code as the migration spells it (`VIDEO_CODEC` → `video_codec`); `null` when unset. */
function codeOf<E extends number>(names: Record<number, string>, value: E): string | null {
	return value > 0 ? (names[value]?.toLowerCase() ?? null) : null;
}

export function submissionView(submission: Submission): SubmissionView {
	return {
		id: submission.id,
		episodeId: submission.episodeId,
		titleName: submission.titleName,
		episodeNumber: submission.episodeNumber,
		source: submission.source === SubmissionSource.GRANT ? 'grant' : 'upload',
		state: STATE[submission.state],
		sizeBytes: Number(submission.sizeBytes),
		receivedBytes: Number(submission.receivedBytes),
		progress: submission.progress,
		refusal: codeOf(Refusal, submission.refusal),
		refusalDetail: submission.refusalDetail,
		failure: codeOf(Failure, submission.failure),
		createdAt: (submission.createdAt ?? new Date(0)).toISOString()
	};
}
