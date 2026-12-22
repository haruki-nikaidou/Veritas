<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import {
		ArrowLeft01Icon,
		DashboardSpeed01Icon,
		FullScreenIcon,
		GoBackward10SecIcon,
		GoForward10SecIcon,
		LeftToRightListBulletIcon,
		Loading03Icon,
		MinimizeScreenIcon,
		NextIcon,
		PauseIcon,
		PlayIcon,
		SubtitleIcon,
		VolumeHighIcon,
		VolumeMute01Icon
	} from '@hugeicons/core-free-icons';
	import { onMount, type Snippet } from 'svelte';
	import { Button } from 'ui-shadcn/button';
	import * as DropdownMenu from 'ui-shadcn/dropdown-menu';
	import { Slider } from 'ui-shadcn/slider';
	import type { PlayerActions, PlayerMenu, PlayerState } from '#lib/components/player/state.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import {
		episodeLine,
		formatDuration,
		type AudioTrackView,
		type ChapterView,
		type EpisodeView,
		type SubtitleView,
		type TitleView
	} from '#lib/stream.js';

	/** The player's controls, over the video: they go away while it plays and the member does nothing. */
	let {
		player,
		actions,
		title,
		episode,
		audio,
		subtitles,
		chapters,
		next
	}: {
		player: PlayerState;
		actions: PlayerActions;
		title: TitleView;
		episode: EpisodeView;
		audio: AudioTrackView[];
		subtitles: SubtitleView[];
		chapters: ChapterView[];
		next: EpisodeView | null;
	} = $props();

	/** How long the controls stay after the last move. */
	const IDLE_MS = 3000;
	/** What the arrow keys and the buttons skip, in seconds. */
	const SKIP = 10;
	const RATES = [0.5, 0.75, 1, 1.25, 1.5, 2];
	/** The value of the subtitles menu that shows none. */
	const OFF = 'off';

	const ICON_BUTTON = 'text-white hover:bg-white/15 active:bg-white/25 aria-expanded:bg-white/25';

	let root: HTMLDivElement;
	let surface: HTMLButtonElement;
	let idle: ReturnType<typeof setTimeout> | undefined;
	/** Whether the member's last action was with a pointer: the button it left focused then has no claim on the keys. */
	let pointed = false;
	let canFullscreen = $state(false);

	/** The time the timeline shows: where it is dragged to, else where the video is. */
	const shown = $derived(player.scrub ?? player.current);
	const silent = $derived(player.muted || player.volume === 0);
	const percent = (seconds: number) => `${player.duration > 0 ? Math.min(100, (seconds / player.duration) * 100) : 0}%`;

	function wake() {
		player.active = true;
		clearTimeout(idle);
		idle = setTimeout(() => (player.active = false), IDLE_MS);
	}

	onMount(() => {
		canFullscreen = document.fullscreenEnabled;
		wake();
		return () => clearTimeout(idle);
	});

	/** A press on the video plays or pauses it; a tap only shows the controls, or hides them. */
	function press(event: MouseEvent) {
		if ((event as PointerEvent).pointerType !== 'touch') {
			actions.toggle();
		} else if (player.controlsVisible) {
			player.active = false;
		} else {
			wake();
		}
	}

	function key(event: KeyboardEvent) {
		const byPointer = pointed;
		pointed = false;
		if (player.menu !== null || event.ctrlKey || event.metaKey || event.altKey) return;
		wake();
		const target = event.target instanceof Element ? event.target.closest<HTMLElement>('button, a, [role="slider"]') : null;
		if (target !== null && target !== surface && root.contains(target)) {
			if (byPointer) target.blur();
			else if ([' ', 'Enter'].includes(event.key)) return;
			else if (target.role === 'slider' && event.key.startsWith('Arrow')) return;
		}
		switch (event.key) {
			case ' ':
			case 'k':
				actions.toggle();
				break;
			case 'ArrowLeft':
				actions.skip(-SKIP);
				break;
			case 'ArrowRight':
				actions.skip(SKIP);
				break;
			case 'ArrowUp':
				actions.setVolume(player.volume + 0.1);
				break;
			case 'ArrowDown':
				actions.setVolume(player.volume - 0.1);
				break;
			case 'm':
				actions.toggleMute();
				break;
			case 'f':
				if (canFullscreen) actions.toggleFullscreen();
				break;
			default:
				return;
		}
		// Before the focused element: it would act on the key too.
		event.preventDefault();
		event.stopPropagation();
	}
</script>

<svelte:window
	onkeydowncapture={key}
	onpointerdowncapture={() => (pointed = true)}
	onpointermove={(event) => {
		if (event.pointerType !== 'touch') wake();
	}}
/>

{#snippet button(label: string, icon: IconSvgElement, onclick: () => void, size = '')}
	<Button variant="ghost" size="icon-lg" class={`${ICON_BUTTON} ${size}`} aria-label={label} title={label} {onclick}>
		<!-- The icon draws itself only once: another icon is another component. -->
		{#key icon}
			<HugeiconsIcon {icon} strokeWidth={2} />
		{/key}
	</Button>
{/snippet}

{#snippet menu(name: PlayerMenu, label: string, icon: IconSvgElement, items: Snippet)}
	<DropdownMenu.Root
		bind:open={() => player.menu === name, (open) => {
			if (open) player.menu = name;
			else if (player.menu === name) player.menu = null;
			wake();
		}}
	>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="ghost" size="icon-lg" class={`${ICON_BUTTON} [&_svg]:size-6!`} aria-label={label} title={label}>
					<HugeiconsIcon {icon} strokeWidth={2} />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content side="top" align="end" class="w-auto">{@render items()}</DropdownMenu.Content>
	</DropdownMenu.Root>
{/snippet}

<div bind:this={root} class="absolute inset-0 text-white select-none">
	<!-- The video itself: under the bars, and all there is while they are away. -->
	<button
		bind:this={surface}
		type="button"
		tabindex="-1"
		aria-label={player.playing ? m.player_pause() : m.player_play()}
		class="absolute inset-0 size-full cursor-[inherit] outline-none"
		onclick={press}
		ondblclick={() => {
			if (canFullscreen) actions.toggleFullscreen();
		}}
	></button>

	<div
		inert={!player.controlsVisible}
		class={[
			'pointer-events-none absolute inset-0 flex flex-col justify-between transition-opacity duration-300 *:pointer-events-auto',
			!player.controlsVisible && 'opacity-0'
		]}
	>
		<div class="flex items-center gap-3 bg-linear-to-b from-black/70 to-transparent px-4 pt-4 pb-12 max-sm:px-2 max-sm:pt-2">
			<!-- Not preloaded: the page it leads to shows where the member is once they leave. -->
			<Button
				href={resolve('/(app)/titles/[title]', { title: title.id })}
				variant="ghost"
				size="icon-lg"
				class={`${ICON_BUTTON} [&_svg]:size-6!`}
				aria-label={m.player_back({ title: title.name })}
				title={m.player_back({ title: title.name })}
				data-sveltekit-preload-data={false}
			>
				<HugeiconsIcon icon={ArrowLeft01Icon} strokeWidth={2} />
			</Button>
			<div class="flex min-w-0 flex-col">
				<h1 class="truncate text-lg font-semibold">{title.name}</h1>
				<p class="truncate text-sm text-white/75">{episodeLine(episode.number, episode.name)}</p>
			</div>
		</div>

		<div class="pointer-events-none! flex items-center justify-center gap-8 *:pointer-events-auto max-sm:gap-5">
			{@render button(m.player_rewind(), GoBackward10SecIcon, () => actions.skip(-SKIP), 'size-14! rounded-full bg-black/30 [&_svg]:size-8!')}
			{#if player.waiting && player.playing}
				<div class="flex size-20 items-center justify-center rounded-full bg-black/30">
					<HugeiconsIcon icon={Loading03Icon} strokeWidth={2} class="size-10 animate-spin" />
				</div>
			{:else}
				{@render button(
					player.playing ? m.player_pause() : m.player_play(),
					player.playing ? PauseIcon : PlayIcon,
					actions.toggle,
					'size-20! rounded-full bg-black/30 [&_svg]:size-10!'
				)}
			{/if}
			{@render button(m.player_forward(), GoForward10SecIcon, () => actions.skip(SKIP), 'size-14! rounded-full bg-black/30 [&_svg]:size-8!')}
		</div>

		<div class="flex flex-col gap-1 bg-linear-to-t from-black/80 to-transparent px-4 pt-12 pb-4 max-sm:px-2 max-sm:pb-2">
			<div class="relative mx-2">
				<!-- What is loaded, and where the chapters start: under the timeline, as far as its thumb travels. -->
				<div class="pointer-events-none absolute inset-x-3 top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-white/20">
					<div class="h-full rounded-full bg-white/30" style="width: {percent(player.buffered)}"></div>
				</div>
				<Slider
					type="single"
					value={Math.floor(shown)}
					max={Math.max(1, Math.floor(player.duration))}
					step={1}
					onValueChange={(value: number) => (player.scrub = value)}
					onValueCommit={(value: number) => {
						player.scrub = null;
						actions.seek(value);
						wake();
					}}
					thumbLabel={m.player_position()}
					thumbValueText={`${formatDuration(shown * 1000)} / ${formatDuration(player.duration * 1000)}`}
					thumbPositioning="exact"
					class="[&_[data-slot=slider-range]]:top-1/2 [&_[data-slot=slider-range]]:h-1.5 [&_[data-slot=slider-range]]:-translate-y-1/2 [&_[data-slot=slider-range]]:rounded-full [&_[data-slot=slider-thumb]]:bg-transparent [&_[data-slot=slider-thumb]]:after:size-4 [&_[data-slot=slider-thumb]]:after:rounded-full [&_[data-slot=slider-track]]:mx-3 [&_[data-slot=slider-track]]:w-auto [&_[data-slot=slider-track]]:bg-transparent"
				/>
				<div class="pointer-events-none absolute inset-x-3 inset-y-0">
					{#each chapters as chapter, index (index)}
						{#if chapter.startMs > 0}
							<span
								class="absolute top-1/2 h-2.5 w-0.5 -translate-1/2 bg-white"
								style="inset-inline-start: {percent(chapter.startMs / 1000)}"
							></span>
						{/if}
					{/each}
				</div>
			</div>

			<div class="flex items-center gap-1 max-sm:gap-0 [&_[data-slot=button]>svg]:size-6!">
				{@render button(
					player.playing ? m.player_pause() : m.player_play(),
					player.playing ? PauseIcon : PlayIcon,
					actions.toggle,
					'max-sm:hidden'
				)}
				{@render button(silent ? m.player_unmute() : m.player_mute(), silent ? VolumeMute01Icon : VolumeHighIcon, actions.toggleMute)}
				<Slider
					type="single"
					value={silent ? 0 : Math.round(player.volume * 100)}
					max={100}
					step={1}
					onValueChange={(value: number) => actions.setVolume(value / 100)}
					thumbLabel={m.player_volume()}
					class="w-28 max-sm:hidden [&_[data-slot=slider-range]]:bg-white [&_[data-slot=slider-thumb]]:bg-transparent [&_[data-slot=slider-thumb]]:after:size-3.5 [&_[data-slot=slider-thumb]]:after:rounded-full [&_[data-slot=slider-track]]:h-1.5 [&_[data-slot=slider-track]]:bg-white/20"
				/>
				<span class="px-2 text-sm whitespace-nowrap tabular-nums">
					{formatDuration(shown * 1000)} / {formatDuration(player.duration * 1000)}
				</span>
				<span class="flex-1"></span>

				{#if next !== null}
					{@const label = m.player_next({ episode: episodeLine(next.number, next.name) })}
					<Button
						href={resolve('/watch/[episode]', { episode: next.id })}
						variant="ghost"
						size="icon-lg"
						class={ICON_BUTTON}
						aria-label={label}
						title={label}
						data-sveltekit-preload-data={false}
					>
						<HugeiconsIcon icon={NextIcon} strokeWidth={2} />
					</Button>
				{/if}

				{#if chapters.length > 0}
					{#snippet chapterItems()}
						<DropdownMenu.Group>
							<DropdownMenu.Label>{m.player_chapters()}</DropdownMenu.Label>
							{#each chapters as chapter, index (index)}
								<DropdownMenu.Item onSelect={() => actions.seek(chapter.startMs / 1000)}>
									<span class="text-muted tabular-nums">{formatDuration(chapter.startMs)}</span>
									{chapter.title || m.chapter_label({ number: index + 1 })}
								</DropdownMenu.Item>
							{/each}
						</DropdownMenu.Group>
					{/snippet}
					{@render menu('chapters', m.player_chapters(), LeftToRightListBulletIcon, chapterItems)}
				{/if}

				{#if audio.length > 1 || subtitles.length > 0}
					{#snippet trackItems()}
						{#if audio.length > 1}
							<DropdownMenu.Group>
								<DropdownMenu.Label>{m.player_audio()}</DropdownMenu.Label>
								<DropdownMenu.RadioGroup
									bind:value={() => String(player.audio), (position) => actions.setAudio(Number(position))}
								>
									{#each audio as track (track.position)}
										<DropdownMenu.RadioItem value={String(track.position)}>{track.label}</DropdownMenu.RadioItem>
									{/each}
								</DropdownMenu.RadioGroup>
							</DropdownMenu.Group>
						{/if}
						{#if audio.length > 1 && subtitles.length > 0}
							<DropdownMenu.Separator />
						{/if}
						{#if subtitles.length > 0}
							<DropdownMenu.Group>
								<DropdownMenu.Label>{m.player_subtitles()}</DropdownMenu.Label>
								<DropdownMenu.RadioGroup
									bind:value={() => player.subtitle ?? OFF, (id) => actions.setSubtitle(id === OFF ? null : id)}
								>
									<DropdownMenu.RadioItem value={OFF}>{m.player_subtitles_off()}</DropdownMenu.RadioItem>
									{#each subtitles as subtitle (subtitle.id)}
										<DropdownMenu.RadioItem value={subtitle.id}>{subtitle.label}</DropdownMenu.RadioItem>
									{/each}
								</DropdownMenu.RadioGroup>
							</DropdownMenu.Group>
						{/if}
					{/snippet}
					{@render menu('tracks', m.player_tracks(), SubtitleIcon, trackItems)}
				{/if}

				{#snippet speedItems()}
					<DropdownMenu.Group>
						<DropdownMenu.Label>{m.player_speed()}</DropdownMenu.Label>
						<DropdownMenu.RadioGroup bind:value={() => String(player.rate), (rate) => actions.setRate(Number(rate))}>
							{#each RATES as rate (rate)}
								<DropdownMenu.RadioItem value={String(rate)}>{rate}×</DropdownMenu.RadioItem>
							{/each}
						</DropdownMenu.RadioGroup>
					</DropdownMenu.Group>
				{/snippet}
				{@render menu('speed', m.player_speed(), DashboardSpeed01Icon, speedItems)}

				{#if canFullscreen}
					{@render button(
						player.fullscreen ? m.player_exit_fullscreen() : m.player_fullscreen(),
						player.fullscreen ? MinimizeScreenIcon : FullScreenIcon,
						actions.toggleFullscreen
					)}
				{/if}
			</div>
		</div>
	</div>
</div>
