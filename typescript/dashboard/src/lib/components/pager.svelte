<script lang="ts">
	import { Button } from 'carbon-components-svelte';
	import ChevronRight from 'carbon-icons-svelte/lib/ChevronRight.svelte';
	import PageFirst from 'carbon-icons-svelte/lib/PageFirst.svelte';
	import { page } from '$app/state';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Keyset pagination of a list: back to the first page, or on to `next`,
	 * the list's `next_page_token`. The token is the URL's `param`; the
	 * page's other parameters (a search) stay. Carbon's `Pagination` and
	 * `PaginationNav` count pages, which a keyset list does not know, so
	 * these are plain link buttons.
	 */
	let { next, param = 'page' }: { next: string | null; param?: string } = $props();

	function href(token: string | null): string {
		const url = new URL(page.url.href);
		if (token === null) url.searchParams.delete(param);
		else url.searchParams.set(param, token);
		return url.pathname + url.search;
	}
</script>

{#if page.url.searchParams.has(param) || next !== null}
	<nav>
		{#if page.url.searchParams.has(param)}
			<Button href={href(null)} kind="tertiary" size="small" icon={PageFirst}>{m.pager_first()}</Button>
		{/if}
		{#if next !== null}
			<Button href={href(next)} kind="tertiary" size="small" icon={ChevronRight}>{m.pager_next()}</Button>
		{/if}
	</nav>
{/if}

<style>
	nav {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}
</style>