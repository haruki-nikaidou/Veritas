/**
 * How much of an episode the player keeps loaded. video.js's HLS engine
 * counts what it loads in seconds, a browser in bytes: an append past the
 * browser's limit is refused, and the engine then drops what it holds up to
 * the playhead, the video's current run of frames with it, so the picture
 * stops and jumps ahead at every segment. Lossless audio passes the limit
 * within a minute. So the engine is asked for the seconds that fit.
 */

/** What Chromium holds of an audio track and of a video track, in bytes. */
const AUDIO_QUOTA_BYTES = 12 * 1024 * 1024;
const VIDEO_QUOTA_BYTES = 150 * 1024 * 1024;
/**
 * The longest segment of each kind, in seconds: the stream agent cuts audio
 * every 6 s, and the video at the first key frame after 6 s, which a video
 * has at least every 10 s.
 */
const AUDIO_SEGMENT_SECONDS = 7;
const VIDEO_SEGMENT_SECONDS = 16;

/**
 * The buffer lengths of video.js's HLS engine (`videojs.Vhs`), in seconds:
 * what it loads ahead of the playhead when playing starts and later, and what
 * it keeps behind.
 */
export interface BufferLengths {
	GOAL_BUFFER_LENGTH: number;
	MAX_GOAL_BUFFER_LENGTH: number;
	BACK_BUFFER_LENGTH: number;
}

/**
 * The seconds of a track to load ahead: half its quota at its average rate,
 * less the segment being appended. The other half is what is kept behind,
 * which the browser gives up first where the track is denser than its
 * average.
 */
function ahead(quotaBytes: number, bitsPerSecond: number, segmentSeconds: number): number {
	return Math.max(1, (quotaBytes * 8) / bitsPerSecond / 2 - segmentSeconds);
}

/** The engine's buffer lengths for a video and the audio track playing with it: its own, or what fits. */
export function bufferLengths(videoBitsPerSecond: number, audioBitsPerSecond: number): BufferLengths {
	const seconds = Math.min(
		ahead(VIDEO_QUOTA_BYTES, videoBitsPerSecond, VIDEO_SEGMENT_SECONDS),
		ahead(AUDIO_QUOTA_BYTES, audioBitsPerSecond, AUDIO_SEGMENT_SECONDS)
	);
	return {
		GOAL_BUFFER_LENGTH: Math.min(30, seconds),
		MAX_GOAL_BUFFER_LENGTH: Math.min(60, seconds),
		BACK_BUFFER_LENGTH: Math.min(30, seconds)
	};
}
