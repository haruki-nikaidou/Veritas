<script lang="ts" generics="T">
	import {
		Breadcrumb,
		BreadcrumbItem,
		Button,
		DataTableSkeleton,
		EmptyState,
		InlineNotification,
		Search
	} from 'carbon-components-svelte';
	import SearchIcon from 'carbon-icons-svelte/lib/Search.svelte';
	import type { Snippet } from 'svelte';
	import { browser } from '$app/env';
	import type { RemoteQuery } from '$app/server';
	import { page } from '$app/state';
	import Pager from '#lib/components/pager.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Asked, Found } from '#lib/sites.js';

	/**
	 * The page of one private site: a search, whose keywords and page are the
	 * URL's `q` and `page`, and what it found. The site is asked nothing
	 * before a search is submitted; an empty one lists the newest.
	 */
	let {
		section,
		site,
		prompt,
		search,
		results
	}: {
		/** The page listing the sites. */
		section: { label: string; href: string };
		site: { id: string; name: string };
		/** What the page says before a search. */
		prompt: string;
		search: (arg: { site: string; keywords: string; page: number }) => RemoteQuery<Asked<Found<T>>>;
		/** Shows the items of a page, at least one. */
		results: Snippet<[T[]]>;
	} = $props();

	const q = $derived(page.url.searchParams.get('q'));
	/** The page asked for; the first one is 0. */
	const pageNo = $derived.by(() => {
		const asked = Number(page.url.searchParams.get('page') ?? 0);
		return Number.isSafeInteger(asked) && asked >= 0 ? asked : 0;
	});
	/** Asked by the browser alone: rendering the page on the server would ask the site as well, for nothing. */
	const found = $derived(q === null || !browser ? null : search({ site: site.id, keywords: q, page: pageNo }));

	/** What the field holds: the URL's keywords until the member types. */
	let text = $derived(q ?? '');
	let form: HTMLFormElement;

	/** Submitting the search that is shown leads nowhere new: ask the site again. */
	function submitted() {
		if (text === q && pageNo === 0) void found?.refresh();
	}
</script>

<div class="scroller">
	<div class="page">
		<Breadcrumb noTrailingSlash>
			<BreadcrumbItem href={section.href}>{section.label}</BreadcrumbItem>
			<BreadcrumbItem isCurrentPage let:props>
				<span {...props}>{site.name}</span>
			</BreadcrumbItem>
		</Breadcrumb>
		<h1>{site.name}</h1>

		<div>
			<form bind:this={form} method="GET" onsubmit={submitted}>
				<!-- Carbon's field keeps Enter to itself. -->
				<Search
					id="site-search"
					name="q"
					labelText={m.site_search_label({ site: site.name })}
					hideLabel
					placeholder={m.site_search_placeholder()}
					closeButtonLabelText={m.search_clear()}
					maxlength={200}
					bind:value={text}
					on:search={() => form.requestSubmit()}
				/>
				<Button type="submit" size="field" icon={SearchIcon}>{m.site_search_submit()}</Button>
			</form>
			<p class="hint">{m.site_slow_hint({ site: site.name })}</p>
		</div>

		{#if q === null}
			<EmptyState titleText={prompt}>
				<svelte:fragment slot="illustration"><SearchIcon size={32} /></svelte:fragment>
			</EmptyState>
		{:else if found === null || found.loading}
			<DataTableSkeleton showHeader={false} showToolbar={false} size="short" rows={8} columns={6} />
		{:else if found.error}
			<InlineNotification
				kind="error"
				lowContrast
				hideCloseButton
				title={m.site_unavailable_title({ site: site.name })}
				subtitle={found.error.message}
			/>
		{:else if found.ready}
			{#if found.current.value === null}
				<InlineNotification
					kind="error"
					lowContrast
					hideCloseButton
					title={m.site_unavailable_title({ site: site.name })}
					subtitle={found.current.unavailable}
				/>
			{:else}
				{@const { items, lastPage } = found.current.value}
				{#if items.length === 0}
					<EmptyState titleText={m.site_search_none()}>
						<svelte:fragment slot="illustration"><SearchIcon size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					{@render results(items)}
				{/if}
				<Pager next={pageNo < lastPage ? String(pageNo + 1) : null} />
			{/if}
		{/if}
	</div>
</div>

<style>
	/* Positioned, as every scroller under the app frame: it holds what Carbon hides inside it. */
	.scroller {
		position: relative;
		overflow-y: auto;
	}

	.page {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
		width: 100%;
		max-width: 80rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	form {
		display: flex;
		gap: var(--cds-spacing-03);
	}

	.hint {
		margin-block-start: var(--cds-spacing-03);
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}

	@media (max-width: 42rem) {
		.page {
			padding: var(--cds-spacing-05) var(--cds-spacing-04);
		}
	}
</style>
