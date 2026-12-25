<script lang="ts">
	import type { Snippet } from 'svelte';

	/**
	 * A page's content: a column that scrolls under the app's header, `size`
	 * wide at most (`sm` 42rem, `md` 48rem, `lg` 56rem, `xl` 64rem), its
	 * parts `gap` apart (`md` 1.5rem, `lg` 2rem).
	 */
	let {
		size = 'xl',
		gap = 'md',
		children
	}: { size?: 'sm' | 'md' | 'lg' | 'xl'; gap?: 'md' | 'lg'; children: Snippet } = $props();
</script>

<div class="scroll">
	<div class="column {size}" class:wide-gap={gap === 'lg'}>
		{@render children()}
	</div>
</div>

<style>
	/* Positioned, as every scroller under the app frame: it holds what Carbon hides inside it. */
	.scroll {
		position: relative;
		flex: 1;
		min-block-size: 0;
		overflow-y: auto;
	}

	.column {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
		inline-size: 100%;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	.wide-gap {
		gap: var(--cds-spacing-07);
	}

	.sm {
		max-inline-size: 42rem;
	}

	.md {
		max-inline-size: 48rem;
	}

	.lg {
		max-inline-size: 56rem;
	}

	.xl {
		max-inline-size: 64rem;
	}

	@media (max-width: 42rem) {
		.column {
			padding: var(--cds-spacing-05) var(--cds-spacing-04);
		}
	}
</style>
