<script lang="ts">
	import { resolve } from '$app/paths';
	import { coverGradient } from '#lib/cover.js';
	import type { TitleView } from '#lib/stream.js';

	/**
	 * A title's cover, upright at 2:3, or cut to 16:9 when `wide`; without one
	 * its name, on a background the name decides.
	 */
	let { title, wide = false, class: className }: { title: TitleView; wide?: boolean; class?: string } = $props();
</script>

<div class={[wide ? 'aspect-video' : 'aspect-[2/3]', 'overflow-hidden rounded-xl bg-surface-secondary', className]}>
	{#if title.coverId !== null}
		<img
			src={resolve('/covers/[cover]', { cover: title.coverId })}
			alt=""
			loading="lazy"
			decoding="async"
			class="size-full object-cover"
		/>
	{:else}
		<div class="flex size-full items-center justify-center p-3" style="background-image: {coverGradient(title.name)}">
			<!-- The name is beside every cover: this one is a picture of it. -->
			<span aria-hidden="true" class="line-clamp-4 text-center text-sm font-semibold break-words text-white">
				{title.name}
			</span>
		</div>
	{/if}
</div>
