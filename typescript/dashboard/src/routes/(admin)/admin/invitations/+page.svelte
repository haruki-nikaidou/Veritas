<script lang="ts">
	import { Button, DataTable, EmptyState, Link, Stack, Tag } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import type { TagProps } from 'carbon-components-svelte/src/Tag/Tag.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import EmailNew from 'carbon-icons-svelte/lib/EmailNew.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import { invitationList, revokeInvitation } from '#lib/invitations.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const mayWrite = $derived(can(data.abilities, 'membership.members.write'));

	const STATUS_LABELS = {
		pending: m.invitation_status_pending,
		accepted: m.invitation_status_accepted,
		expired: m.invitation_status_expired,
		revoked: m.invitation_status_revoked,
		used_up: m.invitation_status_used_up
	};
	const STATUS_TYPES: Record<keyof typeof STATUS_LABELS, TagProps['type']> = {
		pending: 'blue',
		accepted: 'green',
		expired: 'gray',
		revoked: 'red',
		used_up: 'gray'
	};

	type Invitation = Awaited<ReturnType<typeof invitationList>>['invitations'][number];

	const headers = $derived.by(() => {
		const all: DataTableHeader<Invitation>[] = [
			{ key: 'kind', value: m.invitation_for() },
			{ key: 'status', value: m.invitation_status() },
			{ key: 'expiresAt', value: m.invitation_expiry() },
			{ key: 'createdBy', value: m.invitation_created_by() },
			{ key: 'createdAt', value: m.created_at() }
		];
		return mayWrite ? [...all, { key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const] : all;
	});
</script>

<PageTitle parts={[m.admin_invitations(), m.nav_admin()]} />

<!-- A revoked invitation shows its new status in the list: its form toasts only why it was refused. -->
<Stack gap={7}>
	<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
		<h1>{m.admin_invitations()}</h1>
		{#if mayWrite}
			<Button href={resolve('/(admin)/admin/invitations/new')} size="field" icon={Add}>{m.invitation_create()}</Button>
		{/if}
	</Stack>

	<Deferred value={invitationList(page.url.searchParams.get('page') ?? '')}>
		{#snippet children({ invitations, nextPage })}
			<Stack gap={5}>
				{#if invitations.length === 0}
					<EmptyState titleText={m.invitations_none()} headingLevel={2}>
						<svelte:fragment slot="illustration"><EmailNew size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable {headers} rows={invitations} size="short">
						<svelte:fragment slot="cell" let:row={invitation} let:cell>
							{#if cell.key === 'kind'}
								<span class="for">
									{#if invitation.member !== null}
										<Link href={resolve('/(admin)/admin/members/[id]', { id: invitation.member.id })}>
											{invitation.member.name}
										</Link>
									{:else if invitation.group !== null}
										<span class="group">
											<Link href={resolve('/(admin)/admin/groups/[id]', { id: invitation.group.id })}>
												{invitation.group.name}
											</Link>
											<span class="uses">
												{invitation.maxUses === null
													? m.invitation_uses_unlimited({ count: invitation.useCount })
													: m.invitation_uses({ count: invitation.useCount, max: invitation.maxUses })}
											</span>
										</span>
									{/if}
									<Tag type="outline" size="sm">
										{invitation.kind === 'public' ? m.invitation_kind_link() : m.invitation_kind_person()}
									</Tag>
								</span>
							{:else if cell.key === 'status'}
								{#if invitation.status !== null}
									<Tag type={STATUS_TYPES[invitation.status]} size="sm">{STATUS_LABELS[invitation.status]()}</Tag>
								{/if}
							{:else if cell.key === 'expiresAt'}
								<span class="muted">{invitation.expiresAt ? formatDate(invitation.expiresAt) : ''}</span>
							{:else if cell.key === 'createdBy'}
								<SubjectName subject={invitation.createdBy} />
							{:else if cell.key === 'createdAt'}
								<span class="muted">{invitation.createdAt ? formatDate(invitation.createdAt) : ''}</span>
							{:else if cell.key === 'actions' && invitation.status === 'pending'}
								<ConfirmForm
									form={revokeInvitation.for(invitation.id)}
									label={m.invitation_revoke()}
									title={m.invitation_revoke_title()}
									description={invitation.kind === 'public'
										? m.invitation_revoke_public_description()
										: m.invitation_revoke_individual_description()}
									kind="danger-ghost"
								/>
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

	.for {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.group {
		display: flex;
		flex-direction: column;
	}

	.uses {
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		line-height: var(--cds-label-01-line-height);
	}

	.muted {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}
</style>
