<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Film01Icon } from '@hugeicons/core-free-icons';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import TitleGrid from '#lib/components/title-grid.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { createTitle, titles as titlesQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const titles = $derived(await titlesQuery());

	/** The filter is the address: one category, and any number of tags a title must all have. */
	const category = $derived(page.url.searchParams.get('category') ?? '');
	const selected = $derived(page.url.searchParams.getAll('tag'));

	const categories = $derived(
		[...new Set(titles.map((title) => title.category).filter((name) => name !== ''))].sort((a, b) =>
			a.localeCompare(b, getLocale())
		)
	);
	/** Every tag, the one most titles have first. */
	const tags = $derived.by(() => {
		const counts: Record<string, number> = {};
		for (const tag of titles.flatMap((title) => title.tags)) counts[tag] = (counts[tag] ?? 0) + 1;
		return Object.entries(counts)
			.sort(([a, x], [b, y]) => y - x || a.localeCompare(b, getLocale()))
			.map(([tag]) => tag);
	});
	const shown = $derived(
		titles.filter(
			(title) => (category === '' || title.category === category) && selected.every((tag) => title.tags.includes(tag))
		)
	);

	/** The library's address with another filter. */
	function filtered(category: string, tags: string[]): string {
		const params = new URLSearchParams(tags.map((tag) => ['tag', tag]));
		if (category !== '') params.set('category', category);
		return params.size === 0 ? resolve('/(app)/library') : `${resolve('/(app)/library')}?${params}`;
	}
</script>

<PageTitle parts={[m.nav_library()]} />

{#snippet choice(label: string, href: string, chosen: boolean)}
	<Badge {href} variant={chosen ? 'default' : 'outline'} aria-current={chosen ? 'true' : undefined}>{label}</Badge>
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<h1 class="text-2xl font-semibold">{m.nav_library()}</h1>
			{#if data.can.manage}
				<FormDialog
					form={createTitle}
					label={m.title_create()}
					title={m.title_create()}
					submit={m.create()}
					variant="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-title-name">{m.title_name()}</Field.FieldLabel>
						<Input
							id="create-title-name"
							{...createTitle.fields.name.as('text', '')}
							maxlength={200}
							required
							autocomplete="off"
						/>
					</Field.Field>
				</FormDialog>
			{/if}
		</div>

		{#if categories.length > 0 || tags.length > 0}
			<div class="flex flex-col gap-2">
				{#if categories.length > 0}
					<nav aria-label={m.library_categories()} class="flex flex-wrap gap-1.5">
						{@render choice(m.library_all(), filtered('', selected), category === '')}
						{#each categories as name (name)}
							{@render choice(name, filtered(name, selected), name === category)}
						{/each}
					</nav>
				{/if}
				{#if tags.length > 0}
					<nav aria-label={m.library_tags()} class="flex flex-wrap gap-1.5">
						{#each tags as tag (tag)}
							{@const chosen = selected.includes(tag)}
							{@render choice(
								tag,
								filtered(category, chosen ? selected.filter((other) => other !== tag) : [...selected, tag]),
								chosen
							)}
						{/each}
					</nav>
				{/if}
			</div>
		{/if}

		{#if shown.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={Film01Icon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{titles.length === 0 ? m.titles_none() : m.library_no_match()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<TitleGrid titles={shown} />
		{/if}
	</div>
</div>
