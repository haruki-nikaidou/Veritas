<script lang="ts">
	import { Button, DataTable, Tag } from 'carbon-components-svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import { resolve } from '$app/paths';
	import PageTitle from '#lib/components/page-title.svelte';
	import SiteDownloadDialog from '#lib/components/site-download-dialog.svelte';
	import SiteSearch from '#lib/components/site-search.svelte';
	import { formatBytes } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { searchSiteTorrents } from '#lib/sites.remote.js';
	import type { SiteTorrentView } from '#lib/sites.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const headers = $derived([
		{ key: 'title', value: m.pt_col_title() },
		{ key: 'category', value: m.pt_col_category() },
		{ key: 'sizeBytes', value: m.pt_col_size() },
		{ key: 'seeders', value: m.pt_col_seeders() },
		{ key: 'leechers', value: m.pt_col_leechers() },
		{ key: 'snatched', value: m.pt_col_snatched() },
		{ key: 'uploadedAt', value: m.pt_col_uploaded() },
		{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
	] as const);

	let downloading = $state(false);
	/** The torrent the dialog is about. */
	let chosen = $state.raw<SiteTorrentView>();
</script>

<PageTitle parts={[data.privateSite.name, m.nav_pt()]} />

<SiteSearch
	section={{ label: m.nav_pt(), href: resolve('/pt') }}
	site={data.privateSite}
	prompt={m.site_search_prompt({ site: data.privateSite.name })}
	search={searchSiteTorrents}
>
	{#snippet results(torrents)}
		<DataTable size="short" {headers} rows={torrents}>
			<svelte:fragment slot="cell" let:row let:cell>
				{#if cell.key === 'title'}
					<div class="title">
						<span>{row.title}</span>
						{#if row.subtitle}
							<span class="secondary">{row.subtitle}</span>
						{/if}
						{#if row.promotion}
							<span class="secondary">
								<Tag size="sm" type="green">{row.promotion}</Tag>
								{#if row.promotionEndsAt}
									{m.pt_promotion_until({ time: row.promotionEndsAt })}
								{/if}
							</span>
						{/if}
					</div>
				{:else if cell.key === 'sizeBytes'}
					<span class="fixed">{formatBytes(row.sizeBytes)}</span>
				{:else if cell.key === 'uploadedAt'}
					<span class="fixed">{row.uploadedAt}</span>
				{:else if cell.key === 'actions'}
					<Button
						size="small"
						kind="ghost"
						icon={Download}
						onclick={() => {
							chosen = row;
							downloading = true;
						}}
					>
						{m.pt_download()}
					</Button>
				{:else}
					{cell.value}
				{/if}
			</svelte:fragment>
		</DataTable>
	{/snippet}
</SiteSearch>

<SiteDownloadDialog bind:open={downloading} site={data.privateSite} torrent={chosen} />

<style>
	.title {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-01);
		min-width: 16rem;
		padding-block: var(--cds-spacing-03);
		overflow-wrap: anywhere;
	}

	.secondary {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}

	.fixed {
		white-space: nowrap;
	}
</style>
