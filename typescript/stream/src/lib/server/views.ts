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
import type { Continue, HistoryEntry } from 'app-protobuf/stream/api/discovery';
import type { Watched } from 'app-protobuf/stream/api/library';
import {
	MatchState,
	MetadataProvider,
	type Candidate,
	type MetadataApi,
	type TitleMatch
} from 'app-protobuf/stream/api/metadata';
import { error } from '@sveltejs/kit';
import {
	audioLabel,
	type AudioTrackView,
	type CandidateView,
	type ChapterView,
	type ContinueView,
	type EpisodeView,
	type HistoryEntryView,
	type MatchStateView,
	type MetadataApiView,
	type ProviderView,
	type SubmissionStateView,
	type SubmissionView,
	type SubtitleView,
	type TitleMatchView,
	type TitleView,
	type VideoTrackView,
	type VideoView,
	type WatchedView
} from '#lib/stream.js';

/** A message field app-server always sets; its absence is app-server's fault. */
export function present<T>(value: T | undefined): T {
	if (value === undefined) error(502, 'app-server answered without a required field');
	return value;
}

export function titleView(title: Title): TitleView {
	return {
		id: title.id,
		name: title.name,
		originalName: title.originalName,
		synopsis: title.synopsis,
		year: title.year || null,
		category: title.category,
		tags: title.tags,
		coverId: title.coverId || null
	};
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
		durationMs: Number(episode.durationMs),
		thumbnailId: episode.thumbnailId || null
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
		channels: track.channels,
		bitsPerSecond: Number(track.bitsPerSecond)
	};
}

export function videoTrackView(track: Track): VideoTrackView {
	return { bitsPerSecond: Number(track.bitsPerSecond) };
}

export function chapterView({ startMs, title }: Chapter): ChapterView {
	return { startMs: Number(startMs), title };
}

export function watchedView(watched: Watched): WatchedView {
	return {
		episodeId: watched.episodeId,
		positionMs: Number(watched.positionMs),
		durationMs: Number(watched.durationMs),
		finished: watched.finished
	};
}

export function continueView(item: Continue): ContinueView {
	return {
		title: titleView(present(item.title)),
		episodeId: item.episodeId,
		episodeNumber: item.episodeNumber,
		episodeName: item.episodeName,
		positionMs: Number(item.positionMs),
		durationMs: Number(item.durationMs),
		thumbnailId: item.thumbnailId || null
	};
}

export function historyEntryView(entry: HistoryEntry): HistoryEntryView {
	return {
		title: titleView(present(entry.title)),
		episodeId: entry.episodeId,
		episodeNumber: entry.episodeNumber,
		episodeName: entry.episodeName,
		episodesWatched: entry.episodesWatched,
		watchedAt: present(entry.watchedAt).toISOString()
	};
}

const MATCH: Record<MatchState, MatchStateView> = {
	[MatchState.UNSPECIFIED]: 'pending',
	[MatchState.UNRECOGNIZED]: 'pending',
	[MatchState.PENDING]: 'pending',
	[MatchState.MATCHED]: 'matched',
	[MatchState.UNMATCHED]: 'unmatched',
	[MatchState.MANUAL]: 'manual'
};

export const matchStateView = (state: MatchState): MatchStateView => MATCH[state];

const PROVIDER: Record<MetadataProvider, ProviderView | null> = {
	[MetadataProvider.UNSPECIFIED]: null,
	[MetadataProvider.UNRECOGNIZED]: null,
	[MetadataProvider.ANIDB]: 'anidb',
	[MetadataProvider.TMDB]: 'tmdb'
};

export function titleMatchView(match: TitleMatch): TitleMatchView {
	return {
		state: matchStateView(match.state),
		provider: PROVIDER[match.provider],
		reference: match.reference,
		suggestedCategory: match.suggestedCategory,
		suggestedTags: match.suggestedTags
	};
}

export function candidateView({ reference, name, originalName, year, kind }: Candidate): CandidateView {
	return { reference, name, originalName, year: year || null, kind };
}

export function metadataApiView(api: MetadataApi): MetadataApiView {
	return {
		anidbClient: api.anidbClient,
		anidbClientVersion: api.anidbClientVersion,
		anidbTitlesLoadedAt: api.anidbTitlesLoadedAt?.toISOString() ?? null,
		tmdbConfigured: api.tmdbConfigured,
		language: api.language
	};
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
