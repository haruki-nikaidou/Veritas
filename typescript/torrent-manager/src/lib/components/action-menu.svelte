<script lang="ts">
	import type { ActionEntry, TorrentAction } from '#lib/actions.js';
	import type * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';

	/**
	 * The items of a menu of torrent actions, a separator between `groups`.
	 * `menu` is the kind of menu they are in: the toolbar's dropdown and the
	 * rows' context menu share their parts' names. An action is disabled when
	 * it is for one torrent and `count` is not 1, or when it changes
	 * qBittorrent while the agent is `offline`.
	 */
	let {
		menu: Menu,
		groups,
		count,
		offline,
		onaction
	}: {
		menu: Pick<typeof DropdownMenu, 'Group' | 'Item' | 'Separator'>;
		groups: ActionEntry[][];
		count: number;
		offline: boolean;
		onaction: (action: TorrentAction) => void;
	} = $props();
</script>

{#each groups as group, index (index)}
	{#if index > 0}
		<Menu.Separator />
	{/if}
	<Menu.Group>
		{#each group as entry (entry.action)}
			<Menu.Item
				variant={entry.action === 'delete' ? 'destructive' : 'default'}
				disabled={count === 0 || (entry.single && count !== 1) || (entry.manage && offline)}
				onSelect={() => onaction(entry.action)}
			>
				<entry.icon />
				{entry.label()}
			</Menu.Item>
		{/each}
	</Menu.Group>
{/each}
