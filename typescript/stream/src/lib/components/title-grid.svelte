<script lang="ts">
	import { resolve } from '$app/paths';
	import TitleCard from '#lib/components/title-card.svelte';
	import type { TitleView } from '#lib/stream.js';

	/** Titles as a grid of covers, each linking to its page. */
	let { titles }: { titles: TitleView[] } = $props();
</script>

<div
	class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-x-4 gap-y-6 sm:grid-cols-[repeat(auto-fill,minmax(11rem,1fr))]"
>
	{#each titles as title (title.id)}
		<TitleCard {title} href={resolve('/(app)/titles/[title]', { title: title.id })} />
	{/each}
</div>
