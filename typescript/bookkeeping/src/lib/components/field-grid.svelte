<script lang="ts">
	import type { Snippet } from 'svelte';

	/** Short fields side by side, two to a row. */
	let { children }: { children: Snippet } = $props();
</script>

<div class="grid">
	{@render children()}
</div>

<style>
	.grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--cds-spacing-06) var(--cds-spacing-05);
		align-items: start;
	}
</style>
