<script lang="ts">
	import { IconUserCircle } from '@tabler/icons-svelte';
	import * as Avatar from '#lib/components/ui/avatar/index.js';

	/**
	 * A member's picture, or their initials while it loads or when it is
	 * missing or broken. Decorative: the member's name is always beside it.
	 */
	let {
		src,
		name,
		size = 'default',
		class: className
	}: { src: string | null; name: string; size?: 'default' | 'sm' | 'lg'; class?: string } = $props();

	/** The first letters of the name's first and last words. */
	const initials = $derived.by(() => {
		const words = name.trim().split(/\s+/).filter(Boolean);
		const first = Array.from(words[0] ?? '')[0] ?? '';
		const last = words.length > 1 ? (Array.from(words[words.length - 1])[0] ?? '') : '';
		return (first + last).toUpperCase();
	});
</script>

<Avatar.Root {size} class={className} aria-hidden="true">
	{#if src}
		<!-- A member-given URL on another origin. -->
		<Avatar.Image {src} alt="" referrerpolicy="no-referrer" />
	{/if}
	<Avatar.Fallback>
		{#if initials}{initials}{:else}<IconUserCircle />{/if}
	</Avatar.Fallback>
</Avatar.Root>
