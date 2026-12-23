<script lang="ts">
	import { Button, DataTable, EmptyState, Link, Stack, TextInput } from 'carbon-components-svelte';
	import Search from 'carbon-icons-svelte/lib/Search.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import { resolve } from '$app/paths';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const headers = [
		{ key: 'name', value: m.members_name() },
		{ key: 'username', value: m.members_username() },
		{ key: 'state', value: m.members_state() },
		{ key: 'createdAt', value: m.created_at() }
	] as const;
</script>

<PageTitle parts={[m.admin_members(), m.nav_admin()]} />

<Stack gap={7}>
	<h1>{m.admin_members()}</h1>

	<form method="GET">
		<Stack orientation="horizontal" gap={5} align="end" wrap="wrap">
			<div class="query">
				<TextInput
					id="q"
					name="q"
					type="search"
					value={data.query}
					labelText={m.members_search()}
					placeholder={m.members_search_hint()}
				/>
			</div>
			<div class="state">
				<FormSelect
					id="state"
					name="state"
					value={data.state ?? ''}
					labelText={m.members_state()}
					items={[
						{ value: '', label: m.members_state_any() },
						{ value: 'invited', label: m.member_state_invited() },
						{ value: 'active', label: m.member_state_active() },
						{ value: 'suspended', label: m.member_state_suspended() },
						{ value: 'deleted', label: m.member_state_deleted() }
					]}
				/>
			</div>
			<Button type="submit" kind="tertiary" size="field" icon={Search}>{m.members_search_submit()}</Button>
		</Stack>
	</form>

	<Deferred value={data.listing}>
		{#snippet children({ members, nextPage })}
			<Stack gap={5}>
				{#if members.length === 0}
					<EmptyState titleText={m.members_none()} headingLevel={2}>
						<svelte:fragment slot="illustration"><UserMultiple size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable {headers} rows={members} size="short">
						<svelte:fragment slot="cell" let:row={member} let:cell>
							{#if cell.key === 'name'}
								<span class="name">
									<MemberAvatar src={member.avatarUrl} name={member.name} size="sm" />
									<Link href={resolve('/(admin)/admin/members/[id]', { id: member.id })}>{member.name}</Link>
								</span>
							{:else if cell.key === 'state'}
								<MemberStateBadge state={member.state} />
							{:else if cell.key === 'createdAt'}
								<span class="muted">{member.createdAt ? formatDate(member.createdAt) : ''}</span>
							{:else}
								<span class="muted">{member.username ?? ''}</span>
							{/if}
						</svelte:fragment>
					</DataTable>
				{/if}
				<Pager next={nextPage} />
			</Stack>
		{/snippet}
	</Deferred>
</Stack>

<style>
	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	.query {
		inline-size: 16rem;
		max-inline-size: 100%;
	}

	.state {
		inline-size: 12rem;
		max-inline-size: 100%;
	}

	.name {
		display: inline-flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.muted {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}
</style>
