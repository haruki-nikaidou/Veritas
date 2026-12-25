<script lang="ts">
	import { DataTableSkeleton, EmptyState, InlineNotification } from 'carbon-components-svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'ui-carbon/toast';
	import { page } from '$app/state';
	import { runCommand, type TorrentAction } from '#lib/actions.js';
	import { categories as categoriesQuery } from '#lib/categories.remote.js';
	import { layoutOf, type Layout } from '#lib/columns.js';
	import AddTorrentDialog from '#lib/components/add-torrent-dialog.svelte';
	import DetailSheet from '#lib/components/detail-sheet.svelte';
	import FilterList from '#lib/components/filter-list.svelte';
	import ManageDialogs, { type ManageDialog } from '#lib/components/manage-dialogs.svelte';
	import MetadataDialog from '#lib/components/metadata-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import StatusBar from '#lib/components/status-bar.svelte';
	import TorrentTable from '#lib/components/torrent-table.svelte';
	import TorrentToolbar from '#lib/components/torrent-toolbar.svelte';
	import { matchesFilters, NO_FILTERS, type Filters } from '#lib/filters.js';
	import { saveLayout, tableLayout } from '#lib/layout.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { poll } from '#lib/poll.js';
	import { knownSources } from '#lib/settings.remote.js';
	import { DEFAULT_SORT, sortTorrents, type Sort } from '#lib/sort.js';
	import { manage as manageCommand, overview, search } from '#lib/torrents.remote.js';
	import type { TorrentView } from '#lib/torrents.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	/** Rows per page of the list. */
	const PAGE_SIZE = 100;

	/** The `direction` of `move_in_queue` for each queue move. */
	const QUEUE = { queue_top: 'top', queue_up: 'up', queue_down: 'down', queue_bottom: 'bottom' } as const;

	// What the list needs beside the torrents: the categories to file them
	// under and the hosts a member with only `torrents.add` may add from.
	const categories = $derived(await categoriesQuery());
	const hosts = $derived(await knownSources());

	// The list is polled, not loaded: it shows qBittorrent as it is now.
	const live = overview();
	const view = $derived(live.current);
	const torrents = $derived(view?.torrents ?? []);
	/** While the agent is away the last known state is shown, and nothing reaches qBittorrent. */
	const offline = $derived(view?.agent.connected !== true);

	$effect(() => poll(live, 1500));

	// Signed out meanwhile: loading the page again leads to the sign-in page.
	$effect(() => {
		if (live.error?.status === 401) location.reload();
	});

	let chosen = $state.raw<Filters>(NO_FILTERS);
	/** A choice that is gone (a deleted category, a removed tag) no longer filters. */
	const filters = $derived<Filters>({
		status: chosen.status,
		category: chosen.category && !categories.some(({ id }) => id === chosen.category) ? null : chosen.category,
		qbCategory:
			chosen.qbCategory && !view?.qbCategories.some(({ name }) => name === chosen.qbCategory)
				? null
				: chosen.qbCategory,
		tag: chosen.tag && !view?.qbTags.includes(chosen.tag) ? null : chosen.tag
	});

	let query = $state('');
	let term = $state('');
	let resting: ReturnType<typeof setTimeout> | undefined;
	/** The search follows the input once it has rested for 300 ms; clearing it ends the search at once. */
	function setQuery(next: string) {
		query = next;
		clearTimeout(resting);
		const text = next.trim();
		if (text === '') term = '';
		else resting = setTimeout(() => (term = text), 300);
	}
	const searching = $derived(term === '' ? null : search({ q: term, categoryId: filters.category || null }));
	/** The hits last answered, for `hits` alone. */
	let answered: string[] | null = null;
	/** The hits of the last search answered: the list keeps them while the next one is out. */
	const hits = $derived.by(() => {
		if (searching === null) answered = null;
		else if (searching.ready) answered = searching.current;
		return answered;
	});

	let sort = $state.raw<Sort>(DEFAULT_SORT);
	const categoryNames = $derived(new Map(categories.map(({ id, name }) => [id, name])));

	/** The torrents the filters show: in the order of the search while there is one, sorted otherwise. */
	const ordered = $derived.by(() => {
		if (hits === null) {
			return sortTorrents(
				torrents.filter((torrent) => matchesFilters(torrent, filters)),
				sort,
				(torrent) => categoryNames.get(torrent.categoryId ?? '') ?? ''
			);
		}
		const byHash = new Map(torrents.map((torrent) => [torrent.infoHash, torrent]));
		return hits.flatMap((hash) => byHash.get(hash) ?? []).filter((torrent) => matchesFilters(torrent, filters));
	});

	const pages = $derived(Math.max(1, Math.ceil(ordered.length / PAGE_SIZE)));
	/** The page the URL's `page` asks for, starting at 1; the last one when the list got shorter. */
	const current = $derived.by(() => {
		const asked = Number(page.url.searchParams.get('page'));
		return Number.isInteger(asked) && asked >= 1 ? Math.min(asked, pages) : 1;
	});
	const rows = $derived(ordered.slice((current - 1) * PAGE_SIZE, current * PAGE_SIZE));

	const selected = new SvelteSet<string>();
	/** What the toolbar and the context menu act on: the selected rows in sight. */
	const selection = $derived(rows.filter((torrent) => selected.has(torrent.infoHash)));

	let adding = $state(false);
	let editing = $state(false);
	let managing = $state<ManageDialog | null>(null);
	/** The torrents the open dialog is about, as they were when it opened. */
	let targets = $state.raw<TorrentView[]>([]);
	/** The qBittorrent category the open dialog asks about removing. */
	let removing = $state('');

	let detailHash = $state<string | null>(null);
	let detailOpen = $state(false);
	const detailed = $derived(torrents.find((torrent) => torrent.infoHash === detailHash));

	/** The member's columns: kept by LayoutService once they settle for half a second. */
	let layout = $state.raw<Layout>(layoutOf(await tableLayout()));
	let saving: ReturnType<typeof setTimeout> | undefined;
	function keepLayout(next: Layout) {
		clearTimeout(saving);
		saving = setTimeout(() => {
			saveLayout({ columns: next.columns, widths: next.widths as Record<string, number> }).catch(() =>
				toast.error(m.columns_save_failed())
			);
		}, 500);
	}

	/**
	 * Change `on` in qBittorrent at once: `action`, with the values it takes
	 * in `extra`. What it changed shows at once, not at the next poll.
	 */
	async function manage(
		action: string,
		on: TorrentView[],
		extra: { value?: string; direction?: string; indexes?: string[]; priority?: string } = {}
	): Promise<boolean> {
		const done = await runCommand(manageCommand({ action, hashes: on.map((torrent) => torrent.infoHash), ...extra }));
		if (done) {
			void live.refresh();
			void searching?.refresh();
		}
		return done;
	}

	/** Do `action` on `on`: at once, or after the dialog that asks for its values. */
	function act(action: TorrentAction, on: TorrentView[] = selection) {
		if (on.length === 0) return;
		switch (action) {
			case 'details':
				detailHash = on[0].infoHash;
				detailOpen = true;
				break;
			case 'metadata':
				targets = on;
				editing = true;
				break;
			case 'start':
			case 'stop':
			case 'recheck':
			case 'reannounce':
				void manage(action, on);
				break;
			case 'force_start':
				void manage(action, on, { value: 'true' });
				break;
			case 'queue_top':
			case 'queue_up':
			case 'queue_down':
			case 'queue_bottom':
				void manage('move_in_queue', on, { direction: QUEUE[action] });
				break;
			default:
				targets = on;
				managing = action;
		}
	}
</script>

<PageTitle parts={[m.nav_torrents()]} />

<div class="body">
	<aside>
		<FilterList
			{torrents}
			{categories}
			qbCategories={view?.qbCategories ?? []}
			qbTags={view?.qbTags ?? []}
			bind:filters={() => filters, (next) => (chosen = next)}
			manage={data.can.manage && !offline
				? {
						create: () => (managing = 'create_qb_category'),
						remove: (name) => {
							removing = name;
							managing = 'remove_qb_category';
						}
					}
				: undefined}
		/>
	</aside>
	<section>
		<TorrentToolbar
			can={data.can}
			count={selection.length}
			{offline}
			bind:query={() => query, setQuery}
			bind:layout
			onlayout={keepLayout}
			onadd={() => (adding = true)}
			onaction={act}
		/>
		<div class="list">
			{#if live.error}
				<InlineNotification
					kind="error"
					lowContrast
					hideCloseButton
					title={m.load_failed()}
					subtitle={live.error.message}
				/>
			{/if}
			{#if view && !view.agent.connected}
				<InlineNotification
					kind="error"
					lowContrast
					hideCloseButton
					title={m.agent_offline_title()}
					subtitle={m.agent_offline_description()}
				/>
			{:else if view && !view.agent.qbittorrentReachable}
				<InlineNotification
					kind="warning"
					lowContrast
					hideCloseButton
					title={m.qbittorrent_unreachable_title()}
					subtitle={m.qbittorrent_unreachable_description()}
				/>
			{/if}
			{#if searching?.error}
				<InlineNotification
					kind="error"
					lowContrast
					hideCloseButton
					title={m.search_failed()}
					subtitle={searching.error.message}
				/>
			{/if}

			{#if view === undefined}
				{#if !live.error}
					<DataTableSkeleton showHeader={false} showToolbar={false} size="short" rows={8} columns={6} />
				{/if}
			{:else if rows.length === 0}
				<EmptyState titleText={torrents.length === 0 ? m.torrents_none() : m.torrents_no_match()}>
					<svelte:fragment slot="illustration"><Download size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<TorrentTable
					{rows}
					{categoryNames}
					{selected}
					bind:sort
					sortable={hits === null}
					bind:layout
					onlayout={keepLayout}
					can={data.can}
					{offline}
					onaction={act}
					onopen={(hash) => {
						detailHash = hash;
						detailOpen = true;
					}}
				/>
				<Pager next={current < pages ? String(current + 1) : null} />
			{/if}
		</div>
	</section>
</div>
{#if view}
	<StatusBar agent={view.agent} transfer={view.transfer} />
{/if}

<!-- Before the dialogs: overlays stack in this order, and the metadata dialog opens over the sheet. -->
<DetailSheet
	bind:open={() => detailOpen && detailed !== undefined, (open) => (detailOpen = open)}
	torrent={detailed}
	categoryName={categoryNames.get(detailed?.categoryId ?? '')}
	can={data.can}
	{offline}
	onedit={() => detailed && act('metadata', [detailed])}
	onpriority={async (index, priority) =>
		detailed !== undefined &&
		manage('set_file_priority', [detailed], { indexes: [String(index)], priority })}
/>
<AddTorrentDialog
	bind:open={adding}
	can={data.can}
	{hosts}
	qbCategories={view?.qbCategories ?? []}
	qbTags={view?.qbTags ?? []}
/>
<MetadataDialog bind:open={editing} torrent={targets.at(0)} {categories} />
<ManageDialogs
	bind:kind={managing}
	torrents={targets}
	{removing}
	qbCategories={view?.qbCategories ?? []}
	qbTags={view?.qbTags ?? []}
/>

<style>
	.body {
		display: flex;
		flex: 1;
		min-height: 0;
	}

	/* Positioned, as every scroller under the app frame: they hold what Carbon hides inside them. */
	aside,
	.list {
		position: relative;
	}

	aside {
		flex-shrink: 0;
		width: 14rem;
		padding: var(--cds-spacing-03);
		overflow-y: auto;
		border-inline-end: 1px solid var(--cds-border-subtle);
		background-color: var(--cds-layer);
	}

	/* Beside the filters it gives way in width; under them, on a narrow screen, in height. */
	section {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
	}

	.list {
		display: flex;
		flex: 1;
		flex-direction: column;
		gap: var(--cds-spacing-04);
		min-height: 0;
		padding: var(--cds-spacing-04);
		overflow-y: auto;
	}

	/* Narrow screens put the filters above the list, in a short scroller of their own. */
	@media (max-width: 42rem) {
		.body {
			flex-direction: column;
		}

		aside {
			width: auto;
			max-height: 10rem;
			border-inline-end: none;
			border-block-end: 1px solid var(--cds-border-subtle);
		}
	}
</style>
