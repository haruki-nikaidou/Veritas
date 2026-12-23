<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button, DataTable, EmptyState, Heading, Link, Stack, TextInput } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Bot from 'carbon-icons-svelte/lib/Bot.svelte';
	import Search from 'carbon-icons-svelte/lib/Search.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createServiceAccount, serviceAccountList } from '#lib/service-accounts.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const search = $derived(page.url.searchParams.get('q') ?? '');
	const state = $derived(page.url.searchParams.get('state') ?? '');
</script>

<PageTitle parts={[m.admin_service_accounts(), m.nav_admin()]} />

<Stack gap={6}>
	<div class="title">
		<Heading type="heading-04">{m.admin_service_accounts()}</Heading>
		{#if can(data.abilities, 'membership.service_accounts.write')}
			<FormDialog
				form={createServiceAccount}
				label={m.service_accounts_create()}
				title={m.service_accounts_create()}
				description={m.service_accounts_create_description()}
				submit={m.service_accounts_create()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<TextInput
					id="create-username"
					{...createServiceAccount.fields.username.as('text')}
					labelText={m.members_username()}
					autocomplete="off"
					autocapitalize="none"
					spellcheck="false"
					required
				/>
				<TextInput
					id="create-display-name"
					{...createServiceAccount.fields.display_name.as('text')}
					labelText={m.member_display_name()}
					autocomplete="off"
					required
				/>
			</FormDialog>
		{/if}
	</div>

	<form method="GET" class="filters">
		<div class="search">
			<TextInput
				id="q"
				name="q"
				type="search"
				value={search}
				labelText={m.members_search()}
				placeholder={m.members_search_hint()}
			/>
		</div>
		<div class="state">
			<FormSelect
				id="state"
				name="state"
				value={state}
				labelText={m.members_state()}
				items={[
					{ value: '', label: m.members_state_any() },
					{ value: 'active', label: m.member_state_active() },
					{ value: 'suspended', label: m.member_state_suspended() },
					{ value: 'deleted', label: m.member_state_deleted() }
				]}
			/>
		</div>
		<Button type="submit" kind="tertiary" size="field" icon={Search}>{m.members_search_submit()}</Button>
	</form>

	<Deferred
		value={serviceAccountList({ query: search, state, pageToken: page.url.searchParams.get('page') ?? '' })}
	>
		{#snippet children({ accounts, nextPage })}
			{#if accounts.length === 0}
				<EmptyState titleText={m.service_accounts_none()} size="sm">
					<svelte:fragment slot="illustration"><Bot size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					size="short"
					headers={[
						{ key: 'name', value: m.members_name() },
						{ key: 'username', value: m.members_username() },
						{ key: 'state', value: m.members_state() },
						{ key: 'createdAt', value: m.created_at() }
					]}
					rows={accounts}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'name'}
							<Link href={resolve('/(admin)/admin/service-accounts/[id]', { id: row.id })}>{row.name}</Link>
						{:else if cell.key === 'username'}
							<span class="secondary">{row.username}</span>
						{:else if cell.key === 'state'}
							<MemberStateBadge state={row.state} />
						{:else if cell.key === 'createdAt'}
							<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
			<Pager next={nextPage} />
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-05);
	}

	.search {
		flex: 0 1 16rem;
		min-width: 12rem;
	}

	.state {
		flex: 0 1 12rem;
		min-width: 10rem;
	}

	.secondary {
		color: var(--cds-text-secondary);
	}
</style>
