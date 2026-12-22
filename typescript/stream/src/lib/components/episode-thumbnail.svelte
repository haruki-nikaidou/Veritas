<script lang="ts">
	import { resolve } from '$app/paths';
	import type { Snippet } from 'svelte';

	/** A frame of an episode's video, wide at 16:9; `fallback` fills the place of one that has none. */
	let {
		thumbnailId,
		fallback,
		class: className
	}: { thumbnailId: string | null; fallback?: Snippet; class?: string } = $props();
</script>

<div class={['aspect-video overflow-hidden rounded-xl bg-surface-secondary', className]}>
	{#if thumbnailId !== null}
		<img
			src={resolve('/thumbnails/[thumbnail]', { thumbnail: thumbnailId })}
			alt=""
			loading="lazy"
			decoding="async"
			class="size-full object-cover"
		/>
	{:else}
		{@render fallback?.()}
	{/if}
</div>
