<script lang="ts">
	import 'video.js/dist/video-js.css';
	import { onNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import type VideoPlayer from 'video.js/dist/types/player';
	import { bufferLengths, type BufferLengths } from '#lib/components/player/buffer.js';
	import Controls from '#lib/components/player/controls.svelte';
	import { PlayerState, type PlayerActions } from '#lib/components/player/state.svelte.js';
	import { reportPosition } from '#lib/library.remote.js';
	import type {
		AudioTrackView,
		ChapterView,
		EpisodeView,
		SubtitleView,
		TitleView,
		VideoTrackView
	} from '#lib/stream.js';

	/**
	 * An episode over the whole window: video.js plays its HLS (the master
	 * playlist of one audio codec at a time from this app, the media from the
	 * platform bucket) without its own controls, which `controls.svelte` are.
	 * It starts at `resumeMs` and tells app-server where the member is.
	 */
	let {
		title,
		episode,
		video: videoTrack,
		audio,
		subtitles,
		chapters,
		resumeMs,
		next
	}: {
		title: TitleView;
		episode: EpisodeView;
		video: VideoTrackView;
		audio: AudioTrackView[];
		subtitles: SubtitleView[];
		chapters: ChapterView[];
		resumeMs: number;
		/** The next episode that can be watched. */
		next: EpisodeView | null;
	} = $props();

	/** The time between two reports while the video plays. */
	const REPORT_MS = 10_000;
	/** How long leaving the page waits for the last report. */
	const LAST_REPORT_MS = 1500;

	const player = new PlayerState();
	// The page makes a player per episode: these never change under one.
	// svelte-ignore state_referenced_locally
	player.duration = episode.durationMs / 1000;
	// svelte-ignore state_referenced_locally
	player.current = resumeMs / 1000;
	// svelte-ignore state_referenced_locally
	player.audio = audio[0]?.position ?? 0;

	let container: HTMLDivElement;
	let video: VideoPlayer | undefined;
	/** video.js's HLS engine, which reads its buffer lengths whenever it loads. */
	let engine: BufferLengths | undefined;
	/** The text track of each subtitle. */
	const tracks = new Map<string, TextTrack>();

	/** Whether the video is where `player.current` says: not while a source loads, which starts at 0. */
	let settled = false;
	/** Whether any of it was played: an episode only opened is not watched. */
	let played = false;

	/** The master playlist listing `position` and the other tracks of its codec, with it selected. */
	function source(position: number) {
		return {
			src: `${resolve('/watch/[episode]/master.m3u8', { episode: episode.id })}?audio=${position}`,
			type: 'application/x-mpegURL'
		};
	}

	/** Tell app-server where the member is; a report that fails is made up for by the next. */
	async function report() {
		if (!settled || !played) return;
		try {
			await reportPosition({ episodeId: episode.id, positionMs: Math.round(player.current * 1000) });
		} catch {
			// Playing goes on; only the place to resume at is older.
		}
	}

	/** Play; a browser that wants a click first leaves the video paused, with the controls shown. */
	function play() {
		video?.play()?.catch(() => (player.playing = false));
	}

	/** Ask the engine for no more of the video and of audio track `position` than the browser holds. */
	function fit(position: number) {
		const playing = audio.find((track) => track.position === position);
		if (engine === undefined || playing === undefined) return;
		Object.assign(engine, bufferLengths(videoTrack.bitsPerSecond, playing.bitsPerSecond));
	}

	/** Load the master playlist of `position` and go to `time` in it. */
	function load(position: number, time: number, paused: boolean) {
		const created = video;
		if (created === undefined) return;
		// The new source buffers only once played; seek once its first segment is in (a seek at
		// `loadedmetadata` lands on the next segment boundary, seconds later).
		settled = false;
		created.one('canplay', () => {
			if (time > 0) created.currentTime(time);
			if (paused) created.pause();
			settled = true;
		});
		fit(position);
		created.src(source(position));
		play();
	}

	const actions: PlayerActions = {
		toggle() {
			if (video === undefined) return;
			if (video.paused()) play();
			else video.pause();
		},
		seek(seconds) {
			if (video === undefined || !settled) return;
			const time = Math.min(Math.max(seconds, 0), player.duration);
			video.currentTime(time);
			player.current = time;
		},
		skip(delta) {
			actions.seek(player.current + delta);
		},
		setVolume(volume) {
			const level = Math.min(Math.max(volume, 0), 1);
			video?.volume(level);
			video?.muted(level === 0);
		},
		toggleMute() {
			// Unmuting at no volume would be heard as nothing.
			if (player.volume === 0) actions.setVolume(0.5);
			else video?.muted(!player.muted);
		},
		setRate(rate) {
			// The default is what the next source starts with.
			video?.defaultPlaybackRate(rate);
			video?.playbackRate(rate);
		},
		setAudio(position) {
			if (video === undefined || position === player.audio) return;
			const codecOf = (wanted: number) => audio.find((track) => track.position === wanted)?.codec;
			if (codecOf(position) === codecOf(player.audio)) {
				fit(position);
				// The master lists every track of this codec, named by position.
				const listed = video.audioTracks() as unknown as ArrayLike<{ label: string; enabled: boolean }>;
				for (let index = 0; index < listed.length; index++) {
					listed[index].enabled = listed[index].label === String(position);
				}
			} else {
				// Another codec cannot be appended to the same buffer: load its master, where it was.
				load(position, player.current, video.paused());
			}
			player.audio = position;
		},
		setSubtitle(id) {
			for (const [subtitle, track] of tracks) track.mode = subtitle === id ? 'showing' : 'disabled';
			player.subtitle = id;
		},
		toggleFullscreen() {
			// The whole document, not the player: the menus are outside it.
			if (document.fullscreenElement === null) void document.documentElement.requestFullscreen();
			else void document.exitFullscreen();
		}
	};

	onMount(() => {
		let disposed = false;
		let timer: ReturnType<typeof setInterval> | undefined;

		void (async () => {
			// video.js would inject a <style>, which `style-src 'self'` refuses; its stylesheet is imported above.
			window.VIDEOJS_NO_DYNAMIC_STYLE = true;
			const { default: videojs } = await import('video.js');
			if (disposed) return;
			// video.js types everything but its HLS engine, whose buffer lengths are numbers on it.
			const { Vhs } = videojs as unknown as { Vhs: BufferLengths };
			engine = Vhs;

			// video.js replaces the element it is given; this one is not Svelte's.
			const element = document.createElement('video');
			element.className = 'video-js';
			element.setAttribute('playsinline', '');
			container.append(element);

			const created = videojs(element, {
				controls: false,
				controlBar: false,
				bigPlayButton: false,
				loadingSpinner: false,
				textTrackSettings: false,
				fill: true,
				preload: 'auto',
				html5: { vhs: { overrideNative: true }, nativeAudioTracks: false, nativeVideoTracks: false }
			});
			video = created;

			created.on('play', () => (player.playing = true));
			created.on('playing', () => {
				player.waiting = false;
				played = true;
			});
			created.on('waiting', () => (player.waiting = true));
			created.on('canplay', () => (player.waiting = false));
			created.on('pause', () => {
				player.playing = false;
				void report();
			});
			created.on('ended', () => {
				player.playing = false;
				player.current = player.duration;
				void report();
			});
			created.on('timeupdate', () => {
				if (settled) player.current = created.currentTime() ?? 0;
			});
			created.on('durationchange', () => {
				const duration = created.duration();
				if (duration !== undefined && Number.isFinite(duration) && duration > 0) player.duration = duration;
			});
			created.on('progress', () => (player.buffered = created.bufferedEnd()));
			created.on('volumechange', () => {
				player.volume = created.volume() ?? 1;
				player.muted = created.muted() ?? false;
			});
			created.on('ratechange', () => (player.rate = created.playbackRate() ?? 1));

			for (const subtitle of subtitles) {
				const added = created.addRemoteTextTrack(
					{
						kind: 'subtitles',
						src: resolve('/watch/[episode]/subtitles/[subtitle].vtt', { episode: episode.id, subtitle: subtitle.id }),
						srclang: subtitle.language,
						label: subtitle.label
					},
					true
				) as unknown as { track: TextTrack };
				tracks.set(subtitle.id, added.track);
			}

			load(player.audio, resumeMs / 1000, false);
			timer = setInterval(() => {
				if (player.playing) void report();
			}, REPORT_MS);
		})();

		return () => {
			disposed = true;
			clearInterval(timer);
			video?.dispose();
			video = undefined;
		};
	});

	// The page after this one shows where the member is: it waits for the last report, but not for a lost server.
	onNavigate(() => Promise.race([report(), new Promise<void>((done) => setTimeout(done, LAST_REPORT_MS))]));
</script>

<svelte:document onfullscreenchange={() => (player.fullscreen = document.fullscreenElement !== null)} />

<div
	class={[
		'relative size-full overflow-hidden',
		!player.controlsVisible && 'cursor-none',
		// The subtitles make way for the controls.
		'[&_.vjs-text-track-display]:transition-[bottom] [&_.vjs-text-track-display]:duration-300',
		player.controlsVisible && '[&_.vjs-text-track-display]:bottom-28!'
	]}
>
	<div bind:this={container} class="size-full"></div>
	<Controls {player} {actions} {title} {episode} {audio} {subtitles} {chapters} {next} />
</div>
