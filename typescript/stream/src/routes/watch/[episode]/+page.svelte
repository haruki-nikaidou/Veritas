<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowLeft01Icon, ArrowLeft02Icon, ArrowRight01Icon, VideoOffIcon } from '@hugeicons/core-free-icons';
	import Player from '#lib/components/player.svelte';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import { playback as playbackQuery, title as titleQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatDuration } from '#lib/stream.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const playback = $derived(await playbackQuery(params.episode));
	const episodes = $derived(playback === null ? [] : (await titleQuery(playback.title.id)).episodes);
	/** The ready episodes just before and after this one, by number. */
	const neighbours = $derived.by(() => {
		const ready = episodes.filter((episode) => episode.video === 'ready');
		const index = ready.findIndex((episode) => episode.id === params.episode);
		return index < 0 ? { previous: undefined, next: undefined } : { previous: ready[index - 1], next: ready[index + 1] };
	});

	let seek = $state<((seconds: number) => void) | undefined>();
</script>

<svelte:head>
	{#if playback !== null}
		<title>{playback.title.name} · {m.episode_label({ number: playback.episode.number })} · {data.site.name}</title>
	{/if}
</svelte:head>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-4 px-6 py-6 max-sm:px-0 max-sm:py-0">
		{#if playback === null}
			<div class="max-sm:px-3 max-sm:py-4">
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><HugeiconsIcon icon={VideoOffIcon} strokeWidth={2} /></Empty.Media>
						<Empty.Title>{m.error_no_video()}</Empty.Title>
					</Empty.Header>
					<Empty.Content>
						<Button href={resolve('/')} variant="outline" size="sm">{m.nav_library()}</Button>
					</Empty.Content>
				</Empty.Root>
			</div>
		{:else}
			{@const { title, episode } = playback}
			<div class="flex flex-col gap-1 max-sm:px-3 max-sm:pt-3">
				<Button href={resolve('/titles/[title]', { title: title.id })} variant="ghost" size="sm" class="self-start">
					<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} data-icon="inline-start" />
					{title.name}
				</Button>
				<h1 class="text-xl font-semibold break-words">
					{m.episode_label({ number: episode.number })}{episode.name ? ` · ${episode.name}` : ''}
				</h1>
			</div>

			{#key episode.id}
				<Player
					episodeId={episode.id}
					audio={playback.audio}
					subtitles={playback.subtitles}
					chapters={playback.chapters}
					durationMs={episode.durationMs}
					bind:seek
				/>
			{/key}

			<div class="flex flex-wrap items-center justify-between gap-2 max-sm:px-3">
				{#if neighbours.previous}
					<Button href={resolve('/watch/[episode]', { episode: neighbours.previous.id })} variant="outline" size="sm">
						<HugeiconsIcon icon={ArrowLeft01Icon} strokeWidth={2} data-icon="inline-start" />
						{m.episode_label({ number: neighbours.previous.number })}
					</Button>
				{:else}
					<span></span>
				{/if}
				{#if neighbours.next}
					<Button href={resolve('/watch/[episode]', { episode: neighbours.next.id })} variant="outline" size="sm">
						{m.episode_label({ number: neighbours.next.number })}
						<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} data-icon="inline-end" />
					</Button>
				{/if}
			</div>

			{#if playback.chapters.length > 0}
				<section class="flex flex-col gap-2 max-sm:px-3 max-sm:pb-4">
					<h2 class="text-lg font-semibold">{m.player_chapters()}</h2>
					<div class="flex flex-wrap gap-2">
						{#each playback.chapters as chapter, index (index)}
							<Button variant="secondary" size="sm" disabled={seek === undefined} onclick={() => seek?.(chapter.startMs / 1000)}>
								<span class="text-muted-foreground tabular-nums">{formatDuration(chapter.startMs)}</span>
								{chapter.title || m.chapter_label({ number: index + 1 })}
							</Button>
						{/each}
					</div>
				</section>
			{/if}
		{/if}
	</div>
</div>
