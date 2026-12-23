<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowLeft02Icon, Film01Icon, PencilEdit01Icon, PlayIcon } from '@hugeicons/core-free-icons';
	import Cover from '#lib/components/cover.svelte';
	import EpisodeThumbnail from '#lib/components/episode-thumbnail.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import * as Item from 'ui-shadcn/item';
	import { title as titleQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { formatDuration } from '#lib/stream.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const { title, episodes, watched, resume } = $derived(await titleQuery(params.title));

	/** The episode the button plays: where the member goes on, else the first one there is. */
	const play = $derived(resume?.episodeId ?? episodes.find((episode) => episode.video === 'ready')?.id);
	const facts = $derived([title.year, title.category].filter((fact) => fact !== null && fact !== '').join(' · '));

	/** How much of an episode the member watched, from 0 to 1; `null` when they never opened it. */
	function progressOf(episodeId: string): number | null {
		const seen = watched.find((watch) => watch.episodeId === episodeId);
		if (seen === undefined) return null;
		return seen.finished ? 1 : seen.positionMs / seen.durationMs;
	}
</script>

<PageTitle parts={[title.name]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-3">
			<Button href={resolve('/(app)/library')} variant="ghost" size="sm" class="self-start">
				<HugeiconsIcon icon={ArrowLeft02Icon} strokeWidth={2} data-icon="inline-start" />
				{m.nav_library()}
			</Button>
			<div class="flex gap-6 max-sm:flex-col max-sm:gap-4">
				<Cover {title} class="w-40 shrink-0 self-start sm:w-56" />
				<div class="flex min-w-0 flex-1 flex-col gap-3">
					<div class="flex flex-col gap-1">
						<h1 class="text-2xl font-semibold break-words">{title.name}</h1>
						{#if title.originalName && title.originalName !== title.name}
							<p class="break-words text-muted">{title.originalName}</p>
						{/if}
						{#if facts}
							<p class="text-sm text-muted">{facts}</p>
						{/if}
					</div>
					{#if title.tags.length > 0}
						<div class="flex flex-wrap gap-1.5">
							{#each title.tags as tag (tag)}
								<Badge href="{resolve('/(app)/library')}?tag={encodeURIComponent(tag)}" variant="outline">{tag}</Badge>
							{/each}
						</div>
					{/if}
					{#if play !== undefined || data.can.manage}
						<div class="flex flex-wrap gap-2">
							{#if play !== undefined}
								<Button href={resolve('/watch/[episode]', { episode: play })}>
									<HugeiconsIcon icon={PlayIcon} strokeWidth={2} data-icon="inline-start" />
									{resume === null ? m.title_play() : m.title_resume()}
								</Button>
							{/if}
							{#if data.can.manage}
								<Button href={resolve('/(app)/titles/[title]/edit', { title: title.id })} variant="outline">
									<HugeiconsIcon icon={PencilEdit01Icon} strokeWidth={2} data-icon="inline-start" />
									{m.action_edit()}
								</Button>
							{/if}
						</div>
					{/if}
					{#if title.synopsis}
						<p class="text-sm break-words whitespace-pre-line">{title.synopsis}</p>
					{/if}
				</div>
			</div>
		</div>

		<section class="flex flex-col gap-3">
			<h2 class="text-lg font-semibold">{m.episodes()}</h2>
			{#if episodes.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><HugeiconsIcon icon={Film01Icon} strokeWidth={2} /></Empty.Media>
						<Empty.Title>{m.episodes_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Item.Group class="gap-2">
					{#each episodes as episode (episode.id)}
						{@const progress = progressOf(episode.id)}
						{#snippet thumbnail()}
							<EpisodeThumbnail thumbnailId={episode.thumbnailId} class="w-28 sm:w-40">
								{#snippet fallback()}
									<div class="flex size-full items-center justify-center text-muted">
										<HugeiconsIcon icon={Film01Icon} strokeWidth={2} class="size-6" />
									</div>
								{/snippet}
							</EpisodeThumbnail>
						{/snippet}
						<Item.Root variant="outline" size="sm">
							<Item.Media class="w-10 justify-center self-center! text-lg font-semibold tabular-nums max-sm:w-5">{episode.number}</Item.Media>
							{#if episode.video === 'ready'}
								<!-- The name beside it is the same link, for the keyboard and screen readers. -->
								<a href={resolve('/watch/[episode]', { episode: episode.id })} tabindex="-1" aria-hidden="true" class="shrink-0">
									{@render thumbnail()}
								</a>
							{:else}
								<div class="shrink-0">{@render thumbnail()}</div>
							{/if}
							<Item.Content>
								<Item.Title>
									{#if episode.video === 'ready'}
										<a href={resolve('/watch/[episode]', { episode: episode.id })} class="hover:underline">
											{episode.name || m.episode_label({ number: episode.number })}
										</a>
									{:else}
										{episode.name || m.episode_label({ number: episode.number })}
									{/if}
								</Item.Title>
								<Item.Description>
									{#if episode.video === 'ready'}
										{formatDuration(episode.durationMs)}
									{:else if episode.video === 'processing'}
										<Badge variant="secondary">{m.video_processing()}</Badge>
									{:else}
										<Badge variant="outline">{m.video_none()}</Badge>
									{/if}
								</Item.Description>
								{#if episode.video === 'ready' && progress !== null}
									<div class="mt-1 h-1 w-full max-w-48 overflow-hidden rounded-full bg-surface-tertiary">
										<div class="h-full bg-accent" style="width: {progress * 100}%"></div>
									</div>
								{/if}
							</Item.Content>
							{#if episode.video === 'ready'}
								<!-- A narrow screen has no room for it beside the frame, which links there too. -->
								<Item.Actions class="max-sm:hidden">
									<Button href={resolve('/watch/[episode]', { episode: episode.id })} variant="outline" size="sm">
										<HugeiconsIcon icon={PlayIcon} strokeWidth={2} data-icon="inline-start" />
										{m.action_watch()}
									</Button>
								</Item.Actions>
							{/if}
						</Item.Root>
					{/each}
				</Item.Group>
			{/if}
		</section>
	</div>
</div>
