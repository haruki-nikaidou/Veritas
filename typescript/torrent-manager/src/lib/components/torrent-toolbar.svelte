<script lang="ts">
	import { Button, MenuButton, Search } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import { DELETE, MORE_ACTIONS, START, STOP, VIEW_ACTIONS, type TorrentAction } from '#lib/actions.js';
	import type { Layout } from '#lib/columns.js';
	import ActionMenu from '#lib/components/action-menu.svelte';
	import ColumnPicker from '#lib/components/column-picker.svelte';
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

<div class="toolbar">
	{#if can.add || can.addArbitrary}
		<Button size="small" icon={Add} disabled={offline} onclick={onadd}>{m.action_add()}</Button>
	{/if}
	{#if can.manage}
		{#each [START, STOP, DELETE] as entry (entry.action)}
			<Button
				kind={entry === DELETE ? 'danger-tertiary' : 'tertiary'}
				size="small"
				icon={entry.icon}
				disabled={count === 0 || offline}
				onclick={() => onaction(entry.action)}
			>
				{entry.label()}
			</Button>
		{/each}
	{/if}
	<MenuButton labelText={m.action_more()} kind="tertiary" size="sm" disabled={count === 0}>
		<ActionMenu
			groups={can.manage ? [VIEW_ACTIONS, ...MORE_ACTIONS] : [VIEW_ACTIONS]}
			{count}
			{offline}
			{onaction}
		/>
	</MenuButton>
	<div class="end">
		<div class="search">
			<Search
				size="sm"
				bind:value={query}
				labelText={m.search_placeholder()}
				placeholder={m.search_placeholder()}
				closeButtonLabelText={m.search_clear()}
			/>
		</div>
		<ColumnPicker bind:layout {onlayout} />
	</div>
</div>

<style>
	.toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
		padding: var(--cds-spacing-03);
		border-block-end: 1px solid var(--cds-border-subtle);
		background-color: var(--cds-layer);
	}

	.end {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		margin-inline-start: auto;
	}

	.search {
		width: 16rem;
	}

	@media (max-width: 42rem) {
		.end {
			flex: 1 1 100%;
		}

		.search {
			flex: 1;
			width: auto;
		}
	}
</style>
