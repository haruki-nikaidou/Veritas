<script lang="ts">
	import { IconDots, IconPlus } from '@tabler/icons-svelte';
	import { DELETE, MORE_ACTIONS, START, STOP, VIEW_ACTIONS, type TorrentAction } from '#lib/actions.js';
	import type { Layout } from '#lib/columns.js';
	import ActionMenu from '#lib/components/action-menu.svelte';
	import ColumnPicker from '#lib/components/column-picker.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { Can } from '#lib/torrents.js';

	/**
	 * What can be done above the torrent list: add a torrent, act on the
	 * `count` selected ones, search, and choose the columns. While the agent
	 * is `offline` nothing that reaches qBittorrent is offered.
	 */
	let {
		can,
		count,
		offline,
		query = $bindable(''),
		layout = $bindable(),
		onlayout,
		onadd,
		onaction
	}: {
		can: Can;
		count: number;
		offline: boolean;
		query: string;
		layout: Layout;
		onlayout: (layout: Layout) => void;
		onadd: () => void;
		onaction: (action: TorrentAction) => void;
	} = $props();
</script>

<div class="flex flex-wrap items-center gap-2 border-b p-2">
	{#if can.add || can.addArbitrary}
		<Button size="sm" disabled={offline} onclick={onadd}>
			<IconPlus data-icon="inline-start" />
			{m.action_add()}
		</Button>
	{/if}
	{#if can.manage}
		{#each [START, STOP, DELETE] as entry (entry.action)}
			<Button
				variant={entry === DELETE ? 'destructive' : 'outline'}
				size="sm"
				disabled={count === 0 || offline}
				onclick={() => onaction(entry.action)}
			>
				<entry.icon data-icon="inline-start" />
				{entry.label()}
			</Button>
		{/each}
	{/if}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="outline" size="sm" disabled={count === 0}>
					<IconDots data-icon="inline-start" />
					{m.action_more()}
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start" class="min-w-56">
			<ActionMenu
				menu={DropdownMenu}
				groups={can.manage ? [VIEW_ACTIONS, ...MORE_ACTIONS] : [VIEW_ACTIONS]}
				{count}
				{offline}
				{onaction}
			/>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
	<Input
		type="search"
		bind:value={query}
		placeholder={m.search_placeholder()}
		aria-label={m.search_placeholder()}
		class="ms-auto h-8 w-64"
	/>
	<ColumnPicker bind:layout {onlayout} />
</div>
