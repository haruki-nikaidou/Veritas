<script lang="ts">
	import { Button } from 'carbon-components-svelte';
	import ChevronRight from 'carbon-icons-svelte/lib/ChevronRight.svelte';
	import type { Snippet } from 'svelte';
	import type { TreeGroup } from '#lib/admin.js';
	import GroupTreeLevel from '#lib/components/group-tree-level.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** A group of a tree, which opens to the groups under it. */
	let {
		group,
		item,
		exclude
	}: { group: TreeGroup; item: Snippet<[TreeGroup]>; exclude?: string | undefined } = $props();

	let open = $state(false);
</script>

<li>
	<div class="row">
		<span class="toggle" class:open>
			<Button
				kind="ghost"
				size="small"
				icon={ChevronRight}
				iconDescription={open
					? m.groups_tree_collapse({ group: group.name })
					: m.groups_tree_expand({ group: group.name })}
				hideTooltip
				aria-expanded={open}
				onclick={() => (open = !open)}
			/>
		</span>
		{@render item(group)}
	</div>
	{#if open}
		<ul>
			<GroupTreeLevel parentId={group.id} {item} {exclude} />
		</ul>
	{/if}
</li>

<style>
	.row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-02);
	}

	.toggle :global(svg) {
		transition: transform 110ms;
	}

	.open :global(svg) {
		transform: rotate(90deg);
	}

	ul {
		margin-inline-start: var(--cds-spacing-05);
		padding-inline-start: var(--cds-spacing-03);
		border-inline-start: 1px solid var(--cds-border-subtle);
	}
</style>