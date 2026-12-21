<script lang="ts">
	import { Button } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Close from 'carbon-icons-svelte/lib/Close.svelte';
	import type { Filters } from '#lib/filters.js';
	import { m } from '#lib/paraglide/messages.js';
	import { matchesStatus, STATUS_FILTERS, STATUS_LABELS } from '#lib/states.js';
	import type { CategoryView, QbCategoryView, TorrentView } from '#lib/torrents.js';

	/**
	 * The filters beside the torrent list, one choice per group, each with the
	 * number of `torrents` it shows on its own. With `manage`, qBittorrent's
	 * categories can be created and removed here.
	 */
	let {
		torrents,
		categories,
		qbCategories,
		qbTags,
		filters = $bindable(),
		manage
	}: {
		torrents: TorrentView[];
		categories: CategoryView[];
		qbCategories: QbCategoryView[];
		qbTags: string[];
		filters: Filters;
		manage?: { create: () => void; remove: (name: string) => void } | undefined;
	} = $props();

	interface Group {
		key: keyof Filters;
		title: string;
		choices: { value: string | null; label: string; count: number }[];
	}

	const groups = $derived.by((): Group[] => {
		const status = new Map<string, number>();
		const category = new Map<string, number>();
		const qbCategory = new Map<string, number>();
		const tag = new Map<string, number>();
		const count = (map: Map<string, number>, key: string) => map.set(key, (map.get(key) ?? 0) + 1);
		for (const torrent of torrents) {
			for (const filter of STATUS_FILTERS) {
				if (matchesStatus(torrent, filter)) count(status, filter);
			}
			count(category, torrent.categoryId ?? '');
			count(qbCategory, torrent.category);
			if (torrent.tags.length === 0) count(tag, '');
			for (const name of torrent.tags) count(tag, name);
		}
		const all = { value: null, label: m.filter_all(), count: torrents.length };
		return [
			{
				key: 'status',
				title: m.filter_status(),
				choices: STATUS_FILTERS.map((filter) => ({
					value: filter,
					label: STATUS_LABELS[filter](),
					count: status.get(filter) ?? 0
				}))
			},
			{
				key: 'category',
				title: m.filter_category(),
				choices: [
					all,
					...categories.map(({ id, name }) => ({ value: id, label: name, count: category.get(id) ?? 0 })),
					{ value: '', label: m.filter_uncategorized(), count: category.get('') ?? 0 }
				]
			},
			{
				key: 'qbCategory',
				title: m.qb_category(),
				choices: [
					all,
					...qbCategories.map(({ name }) => ({ value: name, label: name, count: qbCategory.get(name) ?? 0 })),
					{ value: '', label: m.qb_category_none(), count: qbCategory.get('') ?? 0 }
				]
			},
			{
				key: 'tag',
				title: m.filter_tag(),
				choices: [
					all,
					...qbTags.map((name) => ({ value: name, label: name, count: tag.get(name) ?? 0 })),
					{ value: '', label: m.filter_untagged(), count: tag.get('') ?? 0 }
				]
			}
		];
	});
</script>

<nav aria-label={m.filter_label()}>
	{#each groups as group (group.key)}
		<section>
			<div class="title">
				<h2>{group.title}</h2>
				{#if manage && group.key === 'qbCategory'}
					<Button
						kind="ghost"
						size="small"
						icon={Add}
						iconDescription={m.qb_category_create()}
						tooltipPosition="left"
						onclick={manage.create}
					/>
				{/if}
			</div>
			{#each group.choices as choice (choice.value)}
				{@const active = filters[group.key] === choice.value}
				<div class="choice">
					<button
						type="button"
						aria-pressed={active}
						onclick={() => (filters = { ...filters, [group.key]: choice.value })}
					>
						<span class="label">{choice.label}</span>
						<span class="count">{choice.count}</span>
					</button>
					{#if manage && group.key === 'qbCategory' && choice.value}
						{@const name = choice.value}
						<Button
							kind="ghost"
							size="small"
							icon={Close}
							iconDescription={m.qb_category_remove_named({ name })}
							tooltipPosition="left"
							onclick={() => manage.remove(name)}
						/>
					{/if}
				</div>
			{/each}
		</section>
	{/each}
</nav>

<style>
	nav {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
	}

	section {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-01);
	}

	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		min-height: 2rem;
	}

	h2 {
		padding-inline: var(--cds-spacing-03);
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		font-weight: var(--cds-label-01-font-weight);
		line-height: var(--cds-label-01-line-height);
		letter-spacing: var(--cds-label-01-letter-spacing);
	}

	.choice {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-01);
	}

	.choice > button {
		display: flex;
		flex: 1;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-width: 0;
		min-height: 2rem;
		padding: var(--cds-spacing-02) var(--cds-spacing-03);
		border: none;
		background: none;
		color: var(--cds-text-secondary);
		font: inherit;
		font-size: var(--cds-body-compact-01-font-size);
		line-height: var(--cds-body-compact-01-line-height);
		text-align: start;
		cursor: pointer;
	}

	.choice > button:hover {
		background-color: var(--cds-layer-hover);
		color: var(--cds-text-primary);
	}

	.choice > button:focus-visible {
		outline: 2px solid var(--cds-focus);
		outline-offset: -2px;
	}

	.choice > button[aria-pressed='true'] {
		background-color: var(--cds-layer-selected);
		color: var(--cds-text-primary);
		box-shadow: inset 3px 0 0 var(--cds-border-interactive);
	}

	.label {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.count {
		margin-inline-start: auto;
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		font-variant-numeric: tabular-nums;
	}
</style>
