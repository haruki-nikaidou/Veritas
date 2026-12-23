<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Film01Icon } from '@hugeicons/core-free-icons';
	import type { Snippet } from 'svelte';
	import Cover from '#lib/components/cover.svelte';
	import EpisodeThumbnail from '#lib/components/episode-thumbnail.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import TitleCard from '#lib/components/title-card.svelte';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import { explore } from '#lib/discovery.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { episodeLine, type TitleView } from '#lib/stream.js';

	const { continueWatching, justAdded, similar } = $derived(await explore());
</script>

<PageTitle parts={[m.nav_explore()]} />

{#snippet row(heading: string, cards: Snippet)}
	<section class="flex flex-col gap-3">
		<h2 class="text-lg font-semibold">{heading}</h2>
		<!-- The padding leaves room for a focused card's ring, which scrolling would clip. -->
		<div class="-m-1 flex gap-4 overflow-x-auto scrollbar-none p-1">{@render cards()}</div>
	</section>
{/snippet}

{#snippet titleCards(titles: TitleView[])}
	{#each titles as title (title.id)}
		<div class="w-36 shrink-0 sm:w-44">
			<TitleCard {title} href={resolve('/(app)/titles/[title]', { title: title.id })} />
		</div>
	{/each}
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="sr-only">{m.nav_explore()}</h1>

		{#if continueWatching.length > 0}
			{#snippet continueCards()}
				{#each continueWatching as item (item.title.id)}
					{#snippet picture()}
						<EpisodeThumbnail thumbnailId={item.thumbnailId}>
							{#snippet fallback()}<Cover title={item.title} wide />{/snippet}
						</EpisodeThumbnail>
					{/snippet}
					<div class="w-60 shrink-0 sm:w-72">
						<TitleCard
							{picture}
							title={item.title}
							href={resolve('/watch/[episode]', { episode: item.episodeId })}
							subline={episodeLine(item.episodeNumber, item.episodeName)}
							progress={item.positionMs / item.durationMs}
						/>
					</div>
				{/each}
			{/snippet}
			{@render row(m.explore_continue(), continueCards)}
		{/if}

		{#if justAdded.length > 0}
			{#snippet addedCards()}
				{@render titleCards(justAdded)}
			{/snippet}
			{@render row(m.explore_just_added(), addedCards)}
		{/if}

		{#if similar.length > 0}
			{#snippet similarCards()}
				{@render titleCards(similar)}
			{/snippet}
			{@render row(m.explore_similar(), similarCards)}
		{/if}

		{#if continueWatching.length === 0 && justAdded.length === 0 && similar.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Film01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.explore_none()}</Empty.Title>
					<Empty.Description>{m.explore_none_description()}</Empty.Description>
				</Empty.Header>
				<Empty.Content>
					<Button href={resolve('/(app)/library')} variant="outline" size="sm">{m.explore_library()}</Button>
				</Empty.Content>
			</Empty.Root>
		{/if}
	</div>
</div>
