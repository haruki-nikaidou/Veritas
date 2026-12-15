<script lang="ts">
	import { IconArrowDown, IconArrowUp } from '@tabler/icons-svelte';
	import type { SvelteSet } from 'svelte/reactivity';
	import { DELETE, MORE_ACTIONS, START, STOP, VIEW_ACTIONS, type TorrentAction } from '#lib/actions.js';
	import ActionMenu from '#lib/components/action-menu.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { formatBytes, formatEta, formatPercent, formatRatio, formatSpeed, formatUnix } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { Sort, SortKey } from '#lib/sort.js';
	import { stateLabel, stateVariant } from '#lib/states.js';
	import type { Can, TorrentView } from '#lib/torrents.js';

	/**
	 * A page of the torrent list. A click selects a row, Ctrl adds or removes
	 * one and Shift takes the rows from the last one clicked; a double click
	 * opens the torrent. A header sorts by its column unless `sortable` is
	 * off (a search gives its own order). The context menu acts on the
	 * selection, which a right click on a row outside it moves there.
	 */
	let {
		rows,
		categoryNames,
		selected,
		sort = $bindable(),
		sortable,
		can,
		offline,
		onaction,
		onopen
	}: {
		rows: TorrentView[];
		/** The names of the categories, by ID. */
		categoryNames: Map<string, string>;
		/** The info-hashes of the selected torrents. */
		selected: SvelteSet<string>;
		sort: Sort;
		sortable: boolean;
		can: Can;
		offline: boolean;
		onaction: (action: TorrentAction) => void;
		onopen: (hash: string) => void;
	} = $props();

	const COLUMNS: { key: SortKey; label: () => string; numeric?: true }[] = [
		{ key: 'name', label: m.column_name },
		{ key: 'size', label: m.column_size, numeric: true },
		{ key: 'progress', label: m.column_progress },
		{ key: 'state', label: m.column_status },
		{ key: 'seeds', label: m.column_seeds, numeric: true },
		{ key: 'peers', label: m.column_peers, numeric: true },
		{ key: 'down', label: m.column_down, numeric: true },
		{ key: 'up', label: m.column_up, numeric: true },
		{ key: 'eta', label: m.column_eta, numeric: true },
		{ key: 'ratio', label: m.column_ratio, numeric: true },
		{ key: 'category', label: m.column_category },
		{ key: 'added', label: m.column_added }
	];

	/** The row a Shift-click extends the selection from. */
	let anchor: string | null = null;

	const count = $derived(rows.filter((row) => selected.has(row.infoHash)).length);

	/** Text sorts A to Z first, everything else largest first. */
	function sortBy(key: SortKey) {
		sort =
			sort.key === key
				? { key, descending: !sort.descending }
				: { key, descending: key !== 'name' && key !== 'state' && key !== 'category' };
	}

	function pick(event: MouseEvent, index: number) {
		// The row's checkbox selects by itself.
		if (event.target instanceof Element && event.target.closest('[role=checkbox]')) return;
		const hash = rows[index].infoHash;
		const extend = event.ctrlKey || event.metaKey;
		const from = event.shiftKey ? rows.findIndex((row) => row.infoHash === anchor) : -1;
		if (from !== -1) {
			if (!extend) selected.clear();
			for (const row of rows.slice(Math.min(from, index), Math.max(from, index) + 1)) selected.add(row.infoHash);
			return;
		}
		if (!extend) {
			selected.clear();
			selected.add(hash);
		} else if (!selected.delete(hash)) {
			selected.add(hash);
		}
		anchor = hash;
	}

	function check(hash: string, checked: boolean) {
		if (checked) selected.add(hash);
		else selected.delete(hash);
		anchor = hash;
	}

	function checkAll(checked: boolean) {
		for (const row of rows) {
			if (checked) selected.add(row.infoHash);
			else selected.delete(row.infoHash);
		}
	}

	function selectForMenu(hash: string) {
		if (selected.has(hash)) return;
		selected.clear();
		selected.add(hash);
		anchor = hash;
	}
</script>

<Table.Root>
	<!-- The table's own container scrolls: the page gives it the height left. -->
	<Table.Header class="sticky top-0 z-10 bg-background">
		<Table.Row>
			<Table.Head class="w-8">
				<Checkbox
					aria-label={m.select_all()}
					indeterminate={count > 0 && count < rows.length}
					bind:checked={() => rows.length > 0 && count === rows.length, checkAll}
				/>
			</Table.Head>
			{#each COLUMNS as column (column.key)}
				<Table.Head
					class={column.numeric ? 'text-end' : undefined}
					aria-sort={!sortable || sort.key !== column.key ? undefined : sort.descending ? 'descending' : 'ascending'}
				>
					<Button variant="ghost" size="sm" class="-mx-2.5" disabled={!sortable} onclick={() => sortBy(column.key)}>
						{column.label()}
						{#if sortable && sort.key === column.key}
							{#if sort.descending}
								<IconArrowDown data-icon="inline-end" />
							{:else}
								<IconArrowUp data-icon="inline-end" />
							{/if}
						{/if}
					</Button>
				</Table.Head>
			{/each}
		</Table.Row>
	</Table.Header>
	<ContextMenu.Root>
		<ContextMenu.Trigger>
			{#snippet child({ props })}
				<Table.Body {...props}>
					{#each rows as torrent, index (torrent.infoHash)}
						{@const category = torrent.categoryId === null ? undefined : categoryNames.get(torrent.categoryId)}
						<Table.Row
							class="cursor-default select-none"
							data-state={selected.has(torrent.infoHash) ? 'selected' : undefined}
							onclick={(event) => pick(event, index)}
							ondblclick={() => onopen(torrent.infoHash)}
							oncontextmenu={() => selectForMenu(torrent.infoHash)}
						>
							<Table.Cell>
								<Checkbox
									aria-label={m.select_row({ name: torrent.title || torrent.name })}
									bind:checked={
										() => selected.has(torrent.infoHash), (checked) => check(torrent.infoHash, checked)
									}
								/>
							</Table.Cell>
							<Table.Cell class="max-w-96">
								<div class="flex flex-col">
									<span class="truncate font-medium">{torrent.title || torrent.name}</span>
									{#if torrent.title}
										<span class="truncate text-xs text-muted-foreground">{torrent.name}</span>
									{/if}
								</div>
							</Table.Cell>
							<Table.Cell class="text-end tabular-nums">{formatBytes(torrent.size)}</Table.Cell>
							<Table.Cell>
								<div class="flex items-center gap-2">
									<Progress value={torrent.progress * 100} class="w-24" />
									<span class="text-xs tabular-nums">{formatPercent(torrent.progress)}</span>
								</div>
							</Table.Cell>
							<Table.Cell>
								<Badge variant={stateVariant(torrent.state)}>{stateLabel(torrent.state)}</Badge>
							</Table.Cell>
							<Table.Cell class="text-end tabular-nums">
								{torrent.seedsConnected} ({torrent.seedsTotal})
							</Table.Cell>
							<Table.Cell class="text-end tabular-nums">
								{torrent.leechersConnected} ({torrent.leechersTotal})
							</Table.Cell>
							<Table.Cell class="text-end tabular-nums">{formatSpeed(torrent.downloadSpeed)}</Table.Cell>
							<Table.Cell class="text-end tabular-nums">{formatSpeed(torrent.uploadSpeed)}</Table.Cell>
							<Table.Cell class="text-end tabular-nums">{formatEta(torrent.etaSeconds)}</Table.Cell>
							<Table.Cell class="text-end tabular-nums">{formatRatio(torrent.ratio)}</Table.Cell>
							<Table.Cell>{category ?? '—'}</Table.Cell>
							<Table.Cell>{formatUnix(torrent.addedAt)}</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			{/snippet}
		</ContextMenu.Trigger>
		<ContextMenu.Content class="min-w-56">
			<ActionMenu
				menu={ContextMenu}
				groups={can.manage ? [VIEW_ACTIONS, [START, STOP], ...MORE_ACTIONS, [DELETE]] : [VIEW_ACTIONS]}
				{count}
				{offline}
				{onaction}
			/>
		</ContextMenu.Content>
	</ContextMenu.Root>
</Table.Root>
