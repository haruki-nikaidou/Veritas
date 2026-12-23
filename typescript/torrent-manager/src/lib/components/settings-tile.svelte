<script lang="ts">
	import { Stack, Tile } from 'carbon-components-svelte';
	import type { Snippet } from 'svelte';

	/** A tile of the Settings page: what it is about, and its controls. */
	let { title, description, children }: { title: string; description: string; children: Snippet } = $props();
</script>

<Tile>
	<Stack gap={6}>
		<div>
			<h2>{title}</h2>
			<p>{description}</p>
		</div>
		{@render children()}
	</Stack>
</Tile>

<style>
	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	p {
		margin-block-start: var(--cds-spacing-02);
		color: var(--cds-text-secondary);
	}
</style>
