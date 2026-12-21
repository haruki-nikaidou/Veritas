<script lang="ts">
	import { UserAvatar } from 'carbon-components-svelte';

	/**
	 * A member's picture, or their initials when it is missing or broken (a
	 * person glyph without initials). Decorative: the member's name is always
	 * beside it.
	 */
	let {
		src,
		name,
		size = 'default',
		class: className
	}: { src: string | null; name: string; size?: 'default' | 'sm' | 'lg'; class?: string } = $props();

	/** Carbon's avatar sizes: 24, 32 and 40 px. */
	const SIZES = { sm: 'sm', default: 'md', lg: 'lg' } as const;

	/** The first letters of the name's first and last words. */
	const initials = $derived.by(() => {
		const words = name.trim().split(/\s+/).filter(Boolean);
		const first = Array.from(words[0] ?? '')[0] ?? '';
		const last = words.length > 1 ? (Array.from(words[words.length - 1])[0] ?? '') : '';
		return (first + last).toUpperCase();
	});
</script>

<!-- A member-given URL on another origin, so the request carries no referrer. -->
<UserAvatar
	size={SIZES[size]}
	{initials}
	image={src ?? undefined}
	imageDescription=""
	imageAttributes={{ referrerpolicy: 'no-referrer' }}
	class={className}
	aria-hidden="true"
/>
