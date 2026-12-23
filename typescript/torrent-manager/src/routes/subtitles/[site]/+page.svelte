<script lang="ts">
	import { Button, DataTable } from 'carbon-components-svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import { resolve } from '$app/paths';
	import PageTitle from '#lib/components/page-title.svelte';
	import SiteSearch from '#lib/components/site-search.svelte';
	import { formatBytes } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { searchSiteSubtitles } from '#lib/sites.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const headers = $derived([
		{ key: 'title', value: m.pt_col_title() },
		{ key: 'language', value: m.sub_col_language() },
		{ key: 'sizeBytes', value: m.pt_col_size() },
		{ key: 'hits', value: m.sub_col_hits() },
		{ key: 'uploadedAt', value: m.pt_col_uploaded() },
		{ key: 'uploader', value: m.sub_col_uploader() },
		{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
	] as const);
</script>

<PageTitle parts={[data.privateSite.name, m.nav_subtitles()]} />

<SiteSearch
	section={{ label: m.nav_subtitles(), href: resolve('/subtitles') }}
	site={data.privateSite}
	prompt={m.site_search_prompt_subtitles({ site: data.privateSite.name })}
	search={searchSiteSubtitles}
>
	{#snippet results(subtitles)}
		<p class="secondary">{m.subtitle_download_hint()}</p>
		<DataTable size="short" {headers} rows={subtitles}>
			<svelte:fragment slot="cell" let:row let:cell>
				{#if cell.key === 'title'}
					<div class="title">{row.title}</div>
				{:else if cell.key === 'sizeBytes'}
					<span class="fixed">{formatBytes(row.sizeBytes)}</span>
				{:else if cell.key === 'uploadedAt'}
					<span class="fixed">{row.uploadedAt}</span>
				{:else if cell.key === 'uploader'}
					{row.uploader || '—'}
				{:else if cell.key === 'actions'}
					<Button
						size="small"
						kind="ghost"
						icon={Download}
						href={resolve('/subtitles/[site]/[id]/download', { site: data.privateSite.id, id: row.id })}
					>
						{m.subtitle_download()}
					</Button>
				{:else}
					{cell.value}
				{/if}
			</svelte:fragment>
		</DataTable>
	{/snippet}
</SiteSearch>

<style>
	.title {
		min-width: 16rem;
		padding-block: var(--cds-spacing-03);
		overflow-wrap: anywhere;
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	.fixed {
		white-space: nowrap;
	}
</style>
