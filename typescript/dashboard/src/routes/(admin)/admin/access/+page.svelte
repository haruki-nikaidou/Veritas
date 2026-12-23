<script lang="ts">
	import { resolve } from '$app/paths';
	import { DataTable, EmptyState, Heading, Link, Stack } from 'carbon-components-svelte';
	import Application from 'carbon-icons-svelte/lib/Application.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.admin_access(), m.nav_admin()]} />

<Stack gap={7}>
	<Stack gap={3}>
		<Heading type="heading-04">{m.admin_access()}</Heading>
		<p class="secondary">{m.access_description()}</p>
	</Stack>

	<Deferred value={data.applications}>
		{#snippet children(applications)}
			{#if applications.length === 0}
				<EmptyState size="sm" titleText={m.access_none()}>
					<svelte:fragment slot="illustration"><Application size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					headers={[
						{ key: 'name', value: m.access_application() },
						{ key: 'launchUrl', value: m.access_launch_url() }
					]}
					rows={applications}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'name'}
							<Link href={resolve('/(admin)/admin/access/[id]', { id: row.id })}>{row.name}</Link>
						{:else}
							<span class="secondary url">{row.launchUrl ?? ''}</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	.secondary {
		color: var(--cds-text-secondary);
	}

	.url {
		overflow-wrap: anywhere;
	}
</style>
