<script lang="ts">
	import { IconPlus, IconX } from '@tabler/icons-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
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

<nav class="flex flex-col gap-4" aria-label={m.filter_label()}>
	{#each groups as group (group.key)}
		<section class="flex flex-col gap-1">
			<div class="flex h-6 items-center justify-between">
				<h2 class="px-2 text-xs font-medium text-muted-foreground">{group.title}</h2>
				{#if manage && group.key === 'qbCategory'}
					<Button variant="ghost" size="icon-xs" aria-label={m.qb_category_create()} onclick={manage.create}>
						<IconPlus />
					</Button>
				{/if}
			</div>
			{#each group.choices as choice (choice.value)}
				{@const active = filters[group.key] === choice.value}
				<div class="flex items-center gap-1">
					<Button
						variant={active ? 'secondary' : 'ghost'}
						size="sm"
						class="min-w-0 flex-1 justify-start"
						aria-pressed={active}
						onclick={() => (filters = { ...filters, [group.key]: choice.value })}
					>
						<span class="truncate">{choice.label}</span>
						<span class="ms-auto text-xs text-muted-foreground tabular-nums">{choice.count}</span>
					</Button>
					{#if manage && group.key === 'qbCategory' && choice.value}
						{@const name = choice.value}
						<Button
							variant="ghost"
							size="icon-xs"
							aria-label={m.qb_category_remove_named({ name })}
							onclick={() => manage.remove(name)}
						>
							<IconX />
						</Button>
					{/if}
				</div>
			{/each}
		</section>
	{/each}
</nav>
