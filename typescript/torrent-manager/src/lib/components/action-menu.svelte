<script lang="ts">
	import { ContextMenuDivider, ContextMenuOption, MenuDivider, MenuItem } from 'carbon-components-svelte';
	import type { ActionEntry, TorrentAction } from '#lib/actions.js';

	/**
	 * The items of a menu of torrent actions, a divider between `groups`:
	 * of the toolbar's menu button, or, with `context`, of the rows' context
	 * menu. An action is disabled when it is for one torrent and `count` is
	 * not 1, or when it changes qBittorrent while the agent is `offline`.
	 */
	let {
		context = false,
		groups,
		count,
		offline,
		onaction
	}: {
		context?: boolean;
		groups: ActionEntry[][];
		count: number;
		offline: boolean;
		onaction: (action: TorrentAction) => void;
	} = $props();

	function disabled(entry: ActionEntry): boolean {
		return count === 0 || (entry.single === true && count !== 1) || (entry.manage === true && offline);
	}
</script>

{#each groups as group, index (index)}
	{#if index > 0}
		{#if context}
			<ContextMenuDivider />
		{:else}
			<MenuDivider />
		{/if}
	{/if}
	{#each group as entry (entry.action)}
		{@const kind = entry.action === 'delete' ? 'danger' : 'default'}
		{#if context}
			<ContextMenuOption
				{kind}
				icon={entry.icon}
				labelText={entry.label()}
				disabled={disabled(entry)}
				on:click={() => onaction(entry.action)}
			/>
		{:else}
			<MenuItem
				{kind}
				icon={entry.icon}
				labelText={entry.label()}
				disabled={disabled(entry)}
				on:click={() => onaction(entry.action)}
			/>
		{/if}
	{/each}
{/each}
