<script lang="ts">
	import { ContextMenu, ProgressBar, Tag } from 'carbon-components-svelte';
	import InlineCheckbox from 'carbon-components-svelte/src/Checkbox/InlineCheckbox.svelte';
	import ArrowsVertical from 'carbon-icons-svelte/lib/ArrowsVertical.svelte';
	import ArrowUp from 'carbon-icons-svelte/lib/ArrowUp.svelte';
	import type { SvelteSet } from 'svelte/reactivity';
	import { DELETE, MORE_ACTIONS, START, STOP, VIEW_ACTIONS, type TorrentAction } from '#lib/actions.js';
	import ActionMenu from '#lib/components/action-menu.svelte';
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
	import { stateLabel, stateTag } from '#lib/states.js';
	import type { Can, TorrentView } from '#lib/torrents.js';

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

	/** The width of the selection column: Carbon's checkbox cell. */
	const CHECK_WIDTH = 48;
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

	/** The rows' body: the context menu opens on it. */
	let body = $state<HTMLTableSectionElement>();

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
		if (event.target instanceof Element && event.target.closest('.bx--checkbox--inline')) return;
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
<div class="scroller">
	<table
		class="table bx--data-table bx--data-table--short"
		class:bx--data-table--sort={sortable}
		style:width="max(100%, {tableWidth}px)"
	>
		<colgroup>
			<col style:width="{CHECK_WIDTH}px" />
			{#each columns as column (column.key)}
				<col style:width="{widthOf(layout, column.key)}px" />
			{/each}
			<col />
		</colgroup>
		<thead>
			<tr>
				<th class="bx--table-column-checkbox">
					<InlineCheckbox
						aria-label={m.select_all()}
						indeterminate={count > 0 && count < rows.length}
						checked={rows.length > 0 && count === rows.length}
						on:change={(event) => checkAll((event.currentTarget as HTMLInputElement).checked)}
					/>
				</th>
				{#each columns as column (column.key)}
					{@const width = widthOf(layout, column.key)}
					{@const active = sortable && sort.key === column.key}
					<th
						class:numeric={column.numeric}
						aria-sort={!active ? undefined : sort.descending ? 'descending' : 'ascending'}
					>
						{#if sortable}
							<!-- Carbon's sort header: its arrow turns with the direction, as in DataTable. -->
							<button
								type="button"
								class="bx--table-sort"
								class:bx--table-sort--active={active}
								class:bx--table-sort--ascending={active && sort.descending}
								onclick={() => sortBy(column.key)}
							>
								<span class="bx--table-header-label">{column.label()}</span>
								<ArrowUp size={20} class="bx--table-sort__icon" />
								<ArrowsVertical size={20} class="bx--table-sort__icon-unsorted" />
							</button>
						{:else}
							<div class="bx--table-header-label">{column.label()}</div>
						{/if}
						<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex: a focusable separator is a widget (WAI-ARIA window splitter) -->
						<div
							role="separator"
							aria-orientation="vertical"
							aria-label={m.column_resize({ name: column.label() })}
							aria-valuenow={width}
							aria-valuemin={MIN_WIDTH}
							aria-valuemax={MAX_WIDTH}
							tabindex="0"
							class="resize"
							class:dragging={dragging?.key === column.key}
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
				<th class="rest"></th>
			</tr>
		</thead>
		<tbody bind:this={body}>
			{#each rows as torrent, index (torrent.infoHash)}
				{@const isSelected = selected.has(torrent.infoHash)}
				<tr
					class:bx--data-table--selected={isSelected}
					aria-selected={isSelected}
					onclick={(event) => pick(event, index)}
					ondblclick={() => onopen(torrent.infoHash)}
					oncontextmenu={() => selectForMenu(torrent.infoHash)}
				>
					<td class="bx--table-column-checkbox">
						<InlineCheckbox
							aria-label={m.select_row({ name: torrent.title || torrent.name })}
							checked={isSelected}
							on:change={(event) =>
								check(torrent.infoHash, (event.currentTarget as HTMLInputElement).checked)}
						/>
					</td>
					{#each columns as column (column.key)}
						{#if column.key === 'name'}
							<td>
								<div class="name">
									<span class="title" title={torrent.title || torrent.name}>
										{torrent.title || torrent.name}
									</span>
									{#if torrent.title}
										<span class="subtitle">{torrent.name}</span>
									{/if}
								</div>
							</td>
						{:else if column.key === 'progress'}
							<td>
								<div class="progress">
									<ProgressBar
										value={torrent.progress * 100}
										size="sm"
										labelText={m.column_progress()}
										hideLabel
									/>
									<span class="figure">{formatPercent(torrent.progress)}</span>
								</div>
							</td>
						{:else if column.key === 'state'}
							<td class="truncate">
								<Tag type={stateTag(torrent.state)} size="sm">{stateLabel(torrent.state)}</Tag>
							</td>
						{:else if column.key === 'tags'}
							<td>
								<div class="tags">
									{#each torrent.tags as tag (tag)}
										<Tag type="outline" size="sm">{tag}</Tag>
									{:else}
										—
									{/each}
								</div>
							</td>
						{:else}
							{@const value = text(column.key, torrent)}
							<td
								class="truncate"
								class:numeric={column.numeric}
								title={column.key === 'save_path' || column.key === 'tracker' ? value : undefined}
							>
								{value}
							</td>
						{/if}
					{/each}
					<td class="rest"></td>
				</tr>
			{/each}
		</tbody>
	</table>
	<ContextMenu target={body}>
		<ActionMenu
			context
			groups={can.manage ? [VIEW_ACTIONS, [START, STOP], ...MORE_ACTIONS, [DELETE]] : [VIEW_ACTIONS]}
			{count}
			{offline}
			{onaction}
		/>
	</ContextMenu>
</div>

<style>
	/* Positioned, as every scroller under the app frame: it holds what Carbon hides in its rows. */
	.scroller {
		position: relative;
		flex: 1;
		min-height: 0;
		overflow: auto;
	}

	.table {
		table-layout: fixed;
	}

	/* Each header cell sticks on its own: the header stays in sight while the rows scroll. */
	.table th {
		position: sticky;
		top: 0;
		z-index: 1;
		white-space: nowrap;
	}

	.table th.numeric .bx--table-header-label,
	.table td.numeric {
		text-align: end;
		font-variant-numeric: tabular-nums;
	}

	.table th .bx--table-header-label {
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.table tbody tr {
		cursor: default;
		user-select: none;
	}

	.table td.rest,
	.table th.rest {
		padding: 0;
	}

	.truncate {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.name {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.title,
	.subtitle {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.title {
		font-weight: 600;
	}

	.subtitle {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.progress {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.progress > :global(.bx--progress-bar) {
		flex: 1;
		min-width: 0;
	}

	.figure {
		flex-shrink: 0;
		font-size: var(--cds-helper-text-01-font-size);
		font-variant-numeric: tabular-nums;
	}

	.tags {
		display: flex;
		gap: var(--cds-spacing-02);
		overflow: hidden;
	}

	/* The edge a column's width is dragged by: a thin rule, thicker while it is used. */
	.resize {
		position: absolute;
		inset-block: 0;
		inset-inline-end: -0.25rem;
		z-index: 2;
		width: 0.5rem;
		cursor: col-resize;
		touch-action: none;
		user-select: none;
	}

	.resize::after {
		content: '';
		position: absolute;
		inset-block: var(--cds-spacing-03);
		inset-inline-start: 50%;
		width: 1px;
		background-color: var(--cds-border-subtle);
	}

	.resize:hover::after,
	.resize.dragging::after {
		width: 2px;
		background-color: var(--cds-border-interactive);
	}

	.resize:focus-visible {
		outline: none;
	}

	.resize:focus-visible::after {
		width: 2px;
		background-color: var(--cds-focus);
	}
</style>
