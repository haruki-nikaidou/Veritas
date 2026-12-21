<script lang="ts">
	import 'video.js/dist/video-js.css';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import type Player from 'video.js/dist/types/player';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { AudioTrackView, ChapterView, SubtitleView } from '#lib/stream.js';

	/**
	 * video.js playing an episode's HLS: the master playlist of one audio
	 * codec at a time from this app, the media from the platform bucket.
	 * `seek` is set once the player is there.
	 */
	let {
		episodeId,
		audio,
		subtitles,
		chapters,
		durationMs,
		seek = $bindable()
	}: {
		episodeId: string;
		audio: AudioTrackView[];
		subtitles: SubtitleView[];
		chapters: ChapterView[];
		durationMs: number;
		seek?: ((seconds: number) => void) | undefined;
	} = $props();

	let container: HTMLDivElement;

	/** The master playlist listing `position` and the other tracks of its codec, with it selected. */
	function source(position: number) {
		return {
			src: `${resolve('/watch/[episode]/master.m3u8', { episode: episodeId })}?audio=${position}`,
			type: 'application/x-mpegURL'
		};
	}

	onMount(() => {
		let player: Player | undefined;
		let disposed = false;

		void (async () => {
			// video.js would inject a <style>, which `style-src 'self'` refuses; its stylesheet is imported above.
			window.VIDEOJS_NO_DYNAMIC_STYLE = true;
			const [{ default: videojs }, { audioMenuButton }] = await Promise.all([
				import('video.js'),
				import('#lib/audio-menu.js')
			]);
			if (disposed) return;

			// video.js replaces the element it is given; this one is not Svelte's.
			const video = document.createElement('video');
			video.className = 'video-js';
			video.setAttribute('playsinline', '');
			container.append(video);

			const first = audio[0]?.position ?? 0;
			const created = videojs(video, {
				controls: true,
				fill: true,
				preload: 'auto',
				html5: { vhs: { overrideNative: true }, nativeAudioTracks: false, nativeVideoTracks: false },
				controlBar: { audioTrackButton: false }
			});
			player = created;
			created.src(source(first));

			for (const subtitle of subtitles) {
				created.addRemoteTextTrack(
					{
						kind: 'subtitles',
						src: resolve('/watch/[episode]/subtitles/[subtitle].vtt', { episode: episodeId, subtitle: subtitle.id }),
						srclang: subtitle.language,
						label: subtitle.label
					},
					true
				);
			}

			if (chapters.length > 0) {
				const track = created.addTextTrack('chapters', m.player_chapters(), getLocale());
				chapters.forEach((chapter, index) => {
					const end = (chapters[index + 1]?.startMs ?? durationMs) / 1000;
					track?.addCue(new VTTCue(chapter.startMs / 1000, end, chapter.title));
				});
			}

			if (audio.length > 1) {
				let current = first;
				const codecOf = (position: number) => audio.find((track) => track.position === position)?.codec;
				const button = audioMenuButton(videojs, created, {
					choices: audio.map(({ position, label }) => ({ position, label })),
					selected: first,
					label: m.player_audio(),
					choose: (position) => {
						if (codecOf(position) === codecOf(current)) {
							// The master lists every track of this codec, named by position.
							const tracks = created.audioTracks() as unknown as ArrayLike<{ label: string; enabled: boolean }>;
							for (let index = 0; index < tracks.length; index++) {
								tracks[index].enabled = tracks[index].label === String(position);
							}
						} else {
							// Another codec cannot be appended to the same buffer: load its master, where it was.
							// The new source buffers only once played; seek once its first segment is in (a
							// seek at `loadedmetadata` lands on the next segment boundary, seconds later).
							const time = created.currentTime() ?? 0;
							const paused = created.paused();
							created.one('canplay', () => {
								created.currentTime(time);
								if (paused) created.pause();
							});
							created.src(source(position));
							void created.play();
						}
						current = position;
					}
				});
				const bar = created.getChild('ControlBar');
				const fullscreen = bar?.getChild('FullscreenToggle');
				const children = bar?.children() ?? [];
				bar?.addChild(button, {}, fullscreen ? children.indexOf(fullscreen) : children.length);
			}

			seek = (seconds) => {
				created.currentTime(seconds);
				if (created.paused()) void created.play();
			};
		})();

		return () => {
			disposed = true;
			seek = undefined;
			player?.dispose();
		};
	});
</script>

<div bind:this={container} class="aspect-video w-full overflow-hidden rounded-lg bg-black"></div>
