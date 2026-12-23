<script lang="ts">
	import {
		DataTable,
		EmptyState,
		InlineNotification,
		Link,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow,
		Tag,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Security from 'carbon-icons-svelte/lib/Security.svelte';
	import TreeView from 'carbon-icons-svelte/lib/TreeView.svelte';
	import { resolve } from '$app/paths';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import CopyButton from '#lib/components/copy-button.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import {
		issueEnrolmentLink,
		memberAccess,
		memberDetails,
		reinstateMember,
		revokeMemberSessions,
		suspendMember
	} from '#lib/members.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const member = $derived(await memberDetails(params.id));
	const mayWrite = $derived(can(data.abilities, 'membership.members.write'));
	const mayRevoke = $derived(can(data.abilities, 'auth.sessions.write'));
	const mayLink = $derived(can(data.abilities, 'auth.enrolment_links.write'));
	/** The enrolment link stays below until the next result: it is shown only once. */
	let issued = $state<{ link: string; expiresAt: Date | null } | null>(null);

	type Access = Awaited<ReturnType<typeof memberAccess>>;
	type Membership = NonNullable<Access['memberships']>[number];
	type OrganizationGrant = NonNullable<Access['organizationGrants']>[number];
	type GroupGrant = NonNullable<Access['groupGrants']>[number];
	/** One row of the grants table: an organization grant, or a group grant with its group. */
	type GrantRow = { id: string; roleId: string; roleName: string; window: OrganizationGrant['window'] } & (
		| { group: null }
		| { group: { id: string; name: string } }
	);

	const membershipHeaders = [
		{ key: 'groupName', value: m.grant_group() },
		{ key: 'window', value: m.window_legend() }
	] as const;
	const grantHeaders = [
		{ key: 'roleName', value: m.grant_role() },
		{ key: 'group', value: m.grant_scope() },
		{ key: 'window', value: m.window_legend() }
	] as const;

	function membershipRows(memberships: Membership[]) {
		const rows: (Membership & { id: string })[] = [];
		for (const membership of memberships) rows.push({ ...membership, id: membership.groupId });
		return rows;
	}

	/** Organization grants first, then group grants. */
	function grantRows(organizationGrants: OrganizationGrant[], groupGrants: GroupGrant[]): GrantRow[] {
		const rows: GrantRow[] = [];
		for (const grant of organizationGrants) {
			rows.push({ id: grant.id, roleId: grant.roleId, roleName: grant.roleName, window: grant.window, group: null });
		}
		for (const grant of groupGrants) {
			rows.push({
				id: grant.id,
				roleId: grant.roleId,
				roleName: grant.roleName,
				window: grant.window,
				group: { id: grant.groupId, name: grant.groupName }
			});
		}
		return rows;
	}
</script>

<PageTitle parts={[member.name, m.admin_members()]} />

<Stack gap={7}>
	<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
		<span class="title">
			<MemberAvatar src={member.avatarUrl} name={member.name} size="lg" />
			<h1>{member.name}</h1>
			<MemberStateBadge state={member.state} />
		</span>
		<Stack orientation="horizontal" gap={3} wrap="wrap">
			{#if mayWrite && member.state === 'active'}
				<ConfirmForm
					form={suspendMember.for(member.id)}
					label={m.member_suspend()}
					title={m.member_suspend_title({ name: member.name })}
					description={m.member_suspend_description()}
					success={() => ((issued = null), null)}
					size="field"
				/>
			{:else if mayWrite && member.state === 'suspended'}
				<ConfirmForm
					form={reinstateMember.for(member.id)}
					label={m.member_reinstate()}
					title={m.member_reinstate_title({ name: member.name })}
					description={m.member_reinstate_description()}
					success={() => ((issued = null), null)}
					kind="tertiary"
					size="field"
				/>
			{/if}
			{#if mayLink && member.state === 'invited'}
				<ConfirmForm
					form={issueEnrolmentLink.for(member.id)}
					label={m.member_enrolment_link()}
					title={m.member_enrolment_link_title({ name: member.name })}
					description={m.member_enrolment_link_description()}
					success={(result) => ((issued = result), null)}
					kind="primary"
					size="field"
				/>
			{/if}
			{#if mayRevoke}
				<ConfirmForm
					form={revokeMemberSessions.for(member.id)}
					label={m.member_revoke_sessions()}
					title={m.member_revoke_sessions_title({ name: member.name })}
					description={m.member_revoke_sessions_description()}
					success={(result) => ((issued = null), m.member_sessions_revoked({ count: result.revoked }))}
					size="field"
				/>
			{/if}
		</Stack>
	</Stack>

	{#if issued !== null}
		<Stack gap={3}>
			<InlineNotification
				kind="success"
				lowContrast
				hideCloseButton
				fullWidth
				title={m.member_enrolment_link_issued()}
				subtitle={issued.expiresAt ? m.member_enrolment_link_once({ date: formatDate(issued.expiresAt) }) : ''}
			/>
			<div class="link">
				<TextInput value={issued.link} readonly labelText={m.member_enrolment_link()} hideLabel />
				<CopyButton value={issued.link} />
			</div>
		</Stack>
	{/if}

	<Tile>
		<Stack gap={5}>
			<h2>{m.member_profile()}</h2>
			<StructuredList condensed flush>
				<StructuredListBody>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.members_username()}</StructuredListCell>
						<StructuredListCell>{member.username ?? '—'}</StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.member_display_name()}</StructuredListCell>
						<StructuredListCell>{member.displayName ?? '—'}</StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.member_avatar_url()}</StructuredListCell>
						<StructuredListCell><span class="break">{member.avatarUrl ?? '—'}</span></StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.member_birthday()}</StructuredListCell>
						<StructuredListCell>{member.birthday ?? '—'}</StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.created_at()}</StructuredListCell>
						<StructuredListCell>{member.createdAt ? formatDate(member.createdAt) : '—'}</StructuredListCell>
					</StructuredListRow>
					{#if member.deletedAt}
						<StructuredListRow>
							<StructuredListCell noWrap>{m.member_deleted_at()}</StructuredListCell>
							<StructuredListCell>{formatDate(member.deletedAt)}</StructuredListCell>
						</StructuredListRow>
					{/if}
					<StructuredListRow>
						<StructuredListCell noWrap>{m.member_contact_addresses()}</StructuredListCell>
						<StructuredListCell>
							<Stack gap={2}>
								{#each member.contactAddresses as address (address.id)}
									<span class="address">
										<span class="break">{address.address}</span>
										{#if address.isPrimary}<Tag type="cool-gray" size="sm">{m.member_address_primary()}</Tag>{/if}
										{#if !address.verified}<Tag type="outline" size="sm">{m.member_address_unverified()}</Tag>{/if}
									</span>
								{:else}
									<span>—</span>
								{/each}
							</Stack>
						</StructuredListCell>
					</StructuredListRow>
				</StructuredListBody>
			</StructuredList>
		</Stack>
	</Tile>

	<Deferred value={memberAccess(params.id)} rows={4}>
		{#snippet children({ memberships, organizationGrants, groupGrants })}
			<Stack gap={9}>
				{#if memberships !== null}
					<section>
						<Stack gap={5}>
							<h2>{m.member_groups()}</h2>
							{#if memberships.length === 0}
								<EmptyState size="sm" titleText={m.member_groups_none()}>
									<svelte:fragment slot="illustration"><TreeView size={32} /></svelte:fragment>
								</EmptyState>
							{:else}
								<DataTable headers={membershipHeaders} rows={membershipRows(memberships)} size="short">
									<svelte:fragment slot="cell" let:row={membership} let:cell>
										{#if cell.key === 'groupName'}
											<Link href={resolve('/(admin)/admin/groups/[id]', { id: membership.groupId })}>
												{membership.groupName}
											</Link>
										{:else}
											<WindowText window={membership.window} />
										{/if}
									</svelte:fragment>
								</DataTable>
							{/if}
						</Stack>
					</section>
				{/if}

				{#if organizationGrants !== null && groupGrants !== null}
					<section>
						<Stack gap={5}>
							<h2>{m.member_grants()}</h2>
							{#if organizationGrants.length === 0 && groupGrants.length === 0}
								<EmptyState size="sm" titleText={m.member_grants_none()}>
									<svelte:fragment slot="illustration"><Security size={32} /></svelte:fragment>
								</EmptyState>
							{:else}
								<DataTable headers={grantHeaders} rows={grantRows(organizationGrants, groupGrants)} size="short">
									<svelte:fragment slot="cell" let:row={grant} let:cell>
										{#if cell.key === 'roleName'}
											<Link href={resolve('/(admin)/admin/roles/[id]', { id: grant.roleId })}>{grant.roleName}</Link>
										{:else if cell.key === 'group'}
											{#if grant.group === null}
												{m.scope_organization()}
											{:else}
												<Link href={resolve('/(admin)/admin/groups/[id]/roles', { id: grant.group.id })}>
													{grant.group.name}
												</Link>
											{/if}
										{:else}
											<WindowText window={grant.window} />
										{/if}
									</svelte:fragment>
								</DataTable>
							{/if}
						</Stack>
					</section>
				{/if}
			</Stack>
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title,
	.address {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.link {
		display: flex;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}

	.link > :global(:first-child) {
		flex: 1;
	}

	.break {
		overflow-wrap: anywhere;
	}
</style>
