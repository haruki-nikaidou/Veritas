<script lang="ts">
	import type { Snippet } from 'svelte';
	import Cover from '#lib/components/cover.svelte';
	import type { TitleView } from '#lib/stream.js';

	/**
	 * A title as its cover, linking to `href`, with `subline` (its year,
	 * when known) under the name. `picture` takes the cover's place, and
	 * `progress`, from 0 to 1, is a bar along its lower edge.
	 */
	let {
		title,
		href,
		subline = title.year === null ? '' : String(title.year),
		picture,
		progress
	}: {
		title: TitleView;
		href: string;
		subline?: string;
		picture?: Snippet;
		progress?: number | undefined;
	} = $props();
</script>

<a {href} class="group flex min-w-0 flex-col gap-2 rounded-xl outline-none focus-visible:status-focused">
	<div class="relative overflow-hidden rounded-xl">
		<div class="transition-transform duration-300 group-hover:scale-105 motion-reduce:transition-none">
			{#if picture}
				{@render picture()}
			{:else}
				<Cover {title} />
			{/if}
		</div>
		{#if progress !== undefined}
			<div class="absolute inset-x-0 bottom-0 h-1 bg-black/50">
				<div class="h-full bg-accent" style="width: {progress * 100}%"></div>
			</div>
		{/if}
	</div>
	<div class="flex min-w-0 flex-col">
		<span class="line-clamp-2 text-sm font-medium break-words">{title.name}</span>
		{#if subline}
			<span class="line-clamp-2 text-xs text-muted">{subline}</span>
		{/if}
	</div>
</a>
