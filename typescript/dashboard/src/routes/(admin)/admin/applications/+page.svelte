<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, DataTable, EmptyState, Heading, Link, Stack, Tag } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Plug from 'carbon-icons-svelte/lib/Plug.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const headers = [
		{ key: 'name', value: m.application_name() },
		{ key: 'protocol', value: m.application_protocol() },
		{ key: 'details', value: m.applications_details(), sort: false },
		{ key: 'createdAt', value: m.created_at() }
	] as const;
</script>

<PageTitle parts={[m.admin_applications(), m.nav_admin()]} />

<Stack gap={7}>
	<div class="title-row">
		<Stack gap={3}>
			<Heading type="heading-04">{m.admin_applications()}</Heading>
			<p class="description">{m.applications_description()}</p>
		</Stack>
		{#if can(data.abilities, 'connection.applications.write')}
			<Button href={resolve('/(admin)/admin/applications/new')} icon={Add}>{m.applications_new()}</Button>
		{/if}
	</div>

	<Deferred value={data.applications}>
		{#snippet children(applications)}
			{#if applications.length === 0}
				<EmptyState size="sm" titleText={m.applications_none()}>
					<svelte:fragment slot="illustration"><Plug size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable {headers} rows={applications}>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'name'}
							<Link href={resolve('/(admin)/admin/applications/[id]', { id: row.id })}>{row.name}</Link>
						{:else if cell.key === 'protocol'}
							<Tag size="sm" type="cool-gray">
								{row.protocol === 'proxy'
									? m.application_protocol_proxy()
									: row.protocol === 'saml'
										? m.application_protocol_saml()
										: m.application_protocol_oidc()}
							</Tag>
							{#if row.protocol === 'oidc'}
								<Tag size="sm" type="outline">
									{row.clientType === 'public' ? m.application_client_public() : m.application_client_confidential()}
								</Tag>
							{/if}
						{:else if cell.key === 'details'}
							{#if row.protocol === 'proxy'}
								<code class="muted">{row.hosts.join(', ')}</code>
							{:else if row.protocol === 'saml'}
								<code class="muted">{row.entityId}</code>
							{:else}
								<span class="muted">{m.applications_redirect_uri_count({ count: row.redirectUris })}</span>
							{/if}
						{:else if cell.key === 'createdAt'}
							<span class="muted">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.description,
	.muted {
		color: var(--cds-text-secondary);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		overflow-wrap: anywhere;
	}
</style>
