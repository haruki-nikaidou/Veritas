<script lang="ts">
	import { Button, SkeletonText } from 'carbon-components-svelte';
	import type { Snippet } from 'svelte';
	import type { TreeGroup } from '#lib/admin.js';
	import GroupTreeLevel from '#lib/components/group-tree-level.svelte';
	import GroupTreeNode from '#lib/components/group-tree-node.svelte';
	import { groupChildren } from '#lib/groups.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The groups under `parentId` (the top of the tree for `null`), loaded a
	 * page at a time from `pageToken`. `item` renders a group's label; the
	 * group `exclude` and everything under it are left out.
	 */
	let {
		parentId,
		pageToken = '',
		item,
		exclude
	}: { parentId: string | null; pageToken?: string; item: Snippet<[TreeGroup]>; exclude?: string | undefined } =
		$props();

	let more = $state(false);
</script>

<svelte:boundary>
	{@const level = await groupChildren({ parentId, pageToken })}
	{#if level.groups.length === 0 && pageToken === ''}
		<li class="note">{m.groups_tree_empty()}</li>
	{/if}
	{#each level.groups as group (group.id)}
		{#if group.id !== exclude}
			<GroupTreeNode {group} {item} {exclude} />
		{/if}
	{/each}
	{#if level.next !== null}
		{#if more}
			<GroupTreeLevel {parentId} pageToken={level.next} {item} {exclude} />
		{:else}
			<li class="indent">
				<Button kind="ghost" size="small" onclick={() => (more = true)}>{m.groups_tree_more()}</Button>
			</li>
		{/if}
	{/if}

	{#snippet pending()}
		<li class="indent"><SkeletonText width="10rem" /></li>
	{/snippet}

	{#snippet failed()}
		<li class="note failed">{m.groups_tree_failed()}</li>
	{/snippet}
</svelte:boundary>

<style>
	/* Lined up with the labels beside the nodes' toggles: a small icon button and the gap after it. */
	.indent,
	.note {
		padding-inline-start: calc(var(--cds-spacing-07) + var(--cds-spacing-02));
	}

	.note {
		padding-block: var(--cds-spacing-02);
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
	}

	.failed {
		color: var(--cds-text-error);
	}
</style>