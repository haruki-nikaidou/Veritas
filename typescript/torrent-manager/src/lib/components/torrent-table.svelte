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
	import {
		clampWidth,
		MAX_WIDTH,
		MIN_WIDTH,
		shownColumns,
		widthOf,
		type ColumnKey,
		type Layout
	} from '#lib/columns.js';
	import {
		formatBytes,
		formatEta,
		formatLimit,
		formatPercent,
		formatRatio,
		formatSpeed,
		formatUnix
	} from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TEXT_KEYS, type Sort, type SortKey } from '#lib/sort.js';
	import { stateLabel, stateVariant } from '#lib/states.js';
	import type { Can, TorrentView } from '#lib/torrents.js';
	import { cn } from '#lib/utils.js';

	/**
	 * A page of the torrent list, in the columns `layout` shows. A click
	 * selects a row, Ctrl adds or removes one and Shift takes the rows from
	 * the last one clicked; a double click opens the torrent. A header sorts
	 * by its column unless `sortable` is off (a search gives its own order),
	 * and its edge drags the column wider or narrower (or the arrow keys, once
	 * focused; a double click gives it back its own width). `onlayout` hears
	 * of each finished change of a width. The context menu acts on the
	 * selection, which a right click on a row outside it moves there.
	 */
	let {
		rows,
		categoryNames,
		selected,
		sort = $bindable(),
		sortable,
		layout = $bindable(),
		onlayout,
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
		layout: Layout;
		onlayout: (layout: Layout) => void;
		can: Can;
		offline: boolean;
		onaction: (action: TorrentAction) => void;
		onopen: (hash: string) => void;
	} = $props();

	/** The width of the selection column. */
	const CHECK_WIDTH = 40;
	/** How far an arrow key moves an edge; with Shift, four times as far. */
	const KEY_STEP = 16;

	const columns = $derived(shownColumns(layout));
	/** The table is as wide as its columns, and at least as wide as its container: a last, empty column takes the rest. */
	const tableWidth = $derived(columns.reduce((sum, column) => sum + widthOf(layout, column.key), CHECK_WIDTH));

	/** The row a Shift-click extends the selection from. */
	let anchor: string | null = null;

	/** The drag in progress: the column, where the pointer started and the width then. */
	let dragging = $state<{ key: ColumnKey; pointer: number; x: number; width: number; rtl: boolean } | null>(null);

	const count = $derived(rows.filter((row) => selected.has(row.infoHash)).length);

	/** Text sorts A to Z first, everything else largest first. */
	function sortBy(key: SortKey) {
		sort = sort.key === key ? { key, descending: !sort.descending } : { key, descending: !TEXT_KEYS[key] };
	}

	function setWidth(key: ColumnKey, width: number | null) {
		const widths = { ...layout.widths };
		if (width === null) delete widths[key];
		else widths[key] = clampWidth(width);
		layout = { ...layout, widths };
	}

	function startDrag(event: PointerEvent, key: ColumnKey) {
		if (event.button !== 0) return;
		const handle = event.currentTarget as HTMLElement;
		handle.setPointerCapture(event.pointerId);
		event.preventDefault();
		dragging = {
			key,
			pointer: event.pointerId,
			x: event.clientX,
			width: widthOf(layout, key),
			rtl: getComputedStyle(handle).direction === 'rtl'
		};
	}

	function drag(event: PointerEvent) {
		if (dragging?.pointer !== event.pointerId) return;
		const moved = (event.clientX - dragging.x) * (dragging.rtl ? -1 : 1);
		setWidth(dragging.key, dragging.width + moved);
	}

	function endDrag(event: PointerEvent) {
		if (dragging?.pointer !== event.pointerId) return;
		const changed = widthOf(layout, dragging.key) !== dragging.width;
		dragging = null;
		if (changed) onlayout(layout);
	}

	function resizeByKey(event: KeyboardEvent, key: ColumnKey) {
		const rtl = getComputedStyle(event.currentTarget as HTMLElement).direction === 'rtl';
		const step = (event.shiftKey ? 4 : 1) * KEY_STEP * (rtl ? -1 : 1);
		if (event.key === 'ArrowRight') setWidth(key, widthOf(layout, key) + step);
		else if (event.key === 'ArrowLeft') setWidth(key, widthOf(layout, key) - step);
		else if (event.key === 'Home') setWidth(key, null);
		else return;
		event.preventDefault();
		onlayout(layout);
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

	/** What a plain column shows for `torrent`. */
	function text(key: ColumnKey, torrent: TorrentView): string {
		switch (key) {
			case 'size':
				return formatBytes(torrent.size);
			case 'total_size':
				return formatBytes(torrent.totalSize);
			case 'seeds':
				return `${torrent.seedsConnected} (${torrent.seedsTotal})`;
			case 'peers':
				return `${torrent.leechersConnected} (${torrent.leechersTotal})`;
			case 'down':
				return formatSpeed(torrent.downloadSpeed);
			case 'up':
				return formatSpeed(torrent.uploadSpeed);
			case 'eta':
				return formatEta(torrent.etaSeconds);
			case 'ratio':
				return formatRatio(torrent.ratio);
			case 'category':
				return (torrent.categoryId !== null && categoryNames.get(torrent.categoryId)) || '—';
			case 'qb_category':
				return torrent.category || '—';
			case 'added':
				return formatUnix(torrent.addedAt);
			case 'completed':
				return formatUnix(torrent.completedAt);
			case 'last_activity':
				return formatUnix(torrent.lastActivityAt);
			case 'downloaded':
				return formatBytes(torrent.downloaded);
			case 'uploaded':
				return formatBytes(torrent.uploaded);
			case 'remaining':
				return formatBytes(torrent.amountLeft);
			case 'availability':
				return torrent.availability < 0 ? '—' : torrent.availability.toFixed(2);
			case 'down_limit':
				return formatLimit(torrent.downloadLimit);
			case 'up_limit':
				return formatLimit(torrent.uploadLimit);
			case 'queue':
				return torrent.priority > 0 ? String(torrent.priority) : '—';
			case 'save_path':
				return torrent.savePath || '—';
			case 'tracker':
				return torrent.tracker || '—';
			default:
				return '';
		}
	}
</script>

<!-- Its own scroller, both ways: the header stays in sight, and the page keeps the pager below. -->
<div class="min-h-0 flex-1 overflow-auto">
	<table class="table-fixed border-collapse text-sm" style:width="max(100%, {tableWidth}px)">
		<colgroup>
			<col style:width="{CHECK_WIDTH}px" />
			{#each columns as column (column.key)}
				<col style:width="{widthOf(layout, column.key)}px" />
			{/each}
			<col />
		</colgroup>
		<thead class="sticky top-0 z-10 bg-background">
			<tr class="border-b">
				<th class="h-10 px-2 text-start align-middle">
					<Checkbox
						aria-label={m.select_all()}
						indeterminate={count > 0 && count < rows.length}
						bind:checked={() => rows.length > 0 && count === rows.length, checkAll}
					/>
				</th>
				{#each columns as column (column.key)}
					{@const width = widthOf(layout, column.key)}
					<th
						class={cn('relative h-10 px-2 align-middle font-medium whitespace-nowrap', column.numeric ? 'text-end' : 'text-start')}
						aria-sort={!sortable || sort.key !== column.key ? undefined : sort.descending ? 'descending' : 'ascending'}
					>
						<Button
							variant="ghost"
							size="sm"
							class="-mx-2.5 max-w-[calc(100%+1.25rem)]"
							disabled={!sortable}
							onclick={() => sortBy(column.key)}
						>
							<span class="truncate">{column.label()}</span>
							{#if sortable && sort.key === column.key}
								{#if sort.descending}
									<IconArrowDown data-icon="inline-end" />
								{:else}
									<IconArrowUp data-icon="inline-end" />
								{/if}
							{/if}
						</Button>
						<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex: a focusable separator is a widget (WAI-ARIA window splitter) -->
						<div
							role="separator"
							aria-orientation="vertical"
							aria-label={m.column_resize({ name: column.label() })}
							aria-valuenow={width}
							aria-valuemin={MIN_WIDTH}
							aria-valuemax={MAX_WIDTH}
							tabindex="0"
							data-dragging={dragging?.key === column.key ? '' : undefined}
							class="absolute inset-y-0 -end-1 z-10 w-2 cursor-col-resize touch-none select-none after:absolute after:inset-y-2 after:start-1/2 after:w-px after:bg-border hover:after:w-0.5 hover:after:bg-primary focus-visible:outline-none focus-visible:after:w-0.5 focus-visible:after:bg-ring data-dragging:after:w-0.5 data-dragging:after:bg-primary"
							onpointerdown={(event) => startDrag(event, column.key)}
							onpointermove={drag}
							onpointerup={endDrag}
							onpointercancel={endDrag}
							onkeydown={(event) => resizeByKey(event, column.key)}
							ondblclick={() => {
								setWidth(column.key, null);
								onlayout(layout);
							}}
						></div>
					</th>
				{/each}
				<th class="p-0"></th>
			</tr>
		</thead>
		<ContextMenu.Root>
			<ContextMenu.Trigger>
				{#snippet child({ props })}
					<tbody {...props}>
						{#each rows as torrent, index (torrent.infoHash)}
							<tr
								class="cursor-default border-b transition-colors select-none hover:bg-muted/50 data-[state=selected]:bg-muted"
								data-state={selected.has(torrent.infoHash) ? 'selected' : undefined}
								onclick={(event) => pick(event, index)}
								ondblclick={() => onopen(torrent.infoHash)}
								oncontextmenu={() => selectForMenu(torrent.infoHash)}
							>
								<td class="p-2 align-middle">
									<Checkbox
										aria-label={m.select_row({ name: torrent.title || torrent.name })}
										bind:checked={
											() => selected.has(torrent.infoHash), (checked) => check(torrent.infoHash, checked)
										}
									/>
								</td>
								{#each columns as column (column.key)}
									{#if column.key === 'name'}
										<td class="p-2 align-middle">
											<div class="flex min-w-0 flex-col">
												<span class="truncate font-medium" title={torrent.title || torrent.name}>
													{torrent.title || torrent.name}
												</span>
												{#if torrent.title}
													<span class="truncate text-xs text-muted-foreground">{torrent.name}</span>
												{/if}
											</div>
										</td>
									{:else if column.key === 'progress'}
										<td class="p-2 align-middle">
											<div class="flex items-center gap-2">
												<Progress value={torrent.progress * 100} class="min-w-0 flex-1" />
												<span class="shrink-0 text-xs tabular-nums">{formatPercent(torrent.progress)}</span>
											</div>
										</td>
									{:else if column.key === 'state'}
										<td class="truncate p-2 align-middle">
											<Badge variant={stateVariant(torrent.state)}>{stateLabel(torrent.state)}</Badge>
										</td>
									{:else if column.key === 'tags'}
										<td class="p-2 align-middle">
											<div class="flex gap-1 overflow-hidden">
												{#each torrent.tags as tag (tag)}
													<Badge variant="outline">{tag}</Badge>
												{:else}
													—
												{/each}
											</div>
										</td>
									{:else}
										{@const value = text(column.key, torrent)}
										<td
											class={cn('truncate p-2 align-middle', column.numeric && 'text-end tabular-nums')}
											title={column.key === 'save_path' || column.key === 'tracker' ? value : undefined}
										>
											{value}
										</td>
									{/if}
								{/each}
								<td class="p-0"></td>
							</tr>
						{/each}
					</tbody>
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
	</table>
</div>
