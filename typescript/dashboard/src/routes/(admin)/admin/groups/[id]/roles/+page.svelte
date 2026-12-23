<script lang="ts">
	import { DataTable, EmptyState, Link, Stack } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Security from 'carbon-icons-svelte/lib/Security.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can, canInGroup } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import RoleField from '#lib/components/role-field.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import {
		grantGroupOrganizationRole,
		grantGroupRole,
		groupDetails,
		groupGrantableRoles,
		groupGrants,
		groupOrganizationGrants,
		revokeGroupOrganizationRole,
		revokeGroupRole,
		setGroupGrantWindow,
		setGroupOrganizationGrantWindow
	} from '#lib/groups.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const [{ group, path }, { groupRoles, organizationRoles }] = $derived(
		await Promise.all([groupDetails(params.id), groupGrantableRoles(params.id)])
	);
	const mayGrantGroup = $derived(
		can(data.abilities, 'membership.grants.write') ||
			canInGroup(data.abilities, 'membership.group.grants.write', path)
	);
	const mayGrantOrganization = $derived(can(data.abilities, 'membership.grants.write'));
	const grantGroup = $derived(grantGroupRole.for(params.id));
	const grantOrganization = $derived(grantGroupOrganizationRole.for(params.id));

	type GroupGrant = Awaited<ReturnType<typeof groupGrants>>['grants'][number];
	type OrganizationGrant = NonNullable<Awaited<ReturnType<typeof groupOrganizationGrants>>>['grants'][number];

	const actions = { key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const;

	const groupHeaders = $derived.by(() => {
		const all: DataTableHeader<GroupGrant>[] = [
			{ key: 'roleName', value: m.grant_role() },
			{ key: 'subject', value: m.grant_holder() },
			{ key: 'window', value: m.window_legend() }
		];
		return mayGrantGroup ? [...all, actions] : all;
	});
	const organizationHeaders = $derived.by(() => {
		const all: DataTableHeader<OrganizationGrant>[] = [
			{ key: 'roleName', value: m.grant_role() },
			{ key: 'window', value: m.window_legend() }
		];
		return mayGrantOrganization ? [...all, actions] : all;
	});
</script>

<PageTitle parts={[m.group_tab_roles(), group.name]} />

<!-- The lists show what changed: the forms toast only why one was refused. -->

{#snippet role(grant: { roleId: string; roleName: string })}
	<Link href={resolve('/(admin)/admin/roles/[id]', { id: grant.roleId })}>{grant.roleName}</Link>
{/snippet}

{#snippet none()}
	<EmptyState size="sm" titleText={m.grants_none()}>
		<svelte:fragment slot="illustration"><Security size={32} /></svelte:fragment>
	</EmptyState>
{/snippet}

<Stack gap={9}>
	<section>
		<Stack gap={5}>
			<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
				<Stack gap={2}>
					<h2>{m.group_roles_members()}</h2>
					<p class="description">{m.group_roles_members_description()}</p>
				</Stack>
				{#if mayGrantGroup && groupRoles.length > 0}
					<FormDialog
						form={grantGroup}
						label={m.grant_create()}
						title={m.group_roles_grant_title({ group: group.name })}
						submit={m.grant_create()}
						kind="primary"
						size="field"
						icon={Add}
					>
						<UsernameField id="grant-username" field={grantGroup.fields.username} />
						<RoleField id="grant-role" field={grantGroup.fields.role_id} roles={groupRoles} />
						<WindowFields id="grant" fields={grantGroup.fields} />
					</FormDialog>
				{/if}
			</Stack>
			<Deferred value={groupGrants({ groupId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
				{#snippet children({ grants, nextPage })}
					<Stack gap={5}>
						{#if grants.length === 0}
							{@render none()}
						{:else}
							<DataTable headers={groupHeaders} rows={grants} size="short">
								<svelte:fragment slot="cell" let:row={grant} let:cell let:rowIndex={i}>
									{#if cell.key === 'roleName'}
										{@render role(grant)}
									{:else if cell.key === 'subject'}
										<SubjectName subject={grant.subject} />
									{:else if cell.key === 'window'}
										<WindowText window={grant.window} />
									{:else if cell.key === 'actions' && grant.subject !== null}
										{@const subject = grant.subject}
										{@const setWindow = setGroupGrantWindow.for(grant.id)}
										{@const revoke = revokeGroupRole.for(grant.id)}
										{#snippet hidden(f: typeof setWindow | typeof revoke)}
											<input {...f.fields.group_id.as('hidden', group.id)} />
											<input {...f.fields.role_id.as('hidden', grant.roleId)} />
											<input {...f.fields.subject_kind.as('hidden', subject.kind)} />
											<input {...f.fields.subject_id.as('hidden', subject.id)} />
										{/snippet}
										<div class="actions">
											<FormDialog
												form={setWindow}
												label={m.window_edit()}
												title={m.window_edit_title({ name: `${grant.roleName} · ${subject.name}` })}
												submit={m.save()}
												kind="ghost"
											>
												{@render hidden(setWindow)}
												<WindowFields id="group-window-{i}" fields={setWindow.fields} window={grant.window} />
											</FormDialog>
											<ConfirmForm
												form={revoke}
												label={m.grant_revoke()}
												title={m.grant_revoke_title({ role: grant.roleName, holder: subject.name })}
												description={m.grant_revoke_description()}
												kind="danger-ghost"
											>
												{@render hidden(revoke)}
											</ConfirmForm>
										</div>
									{/if}
								</svelte:fragment>
							</DataTable>
						{/if}
						<Pager next={nextPage} />
					</Stack>
				{/snippet}
			</Deferred>
		</Stack>
	</section>

	<Deferred
		value={groupOrganizationGrants({ groupId: params.id, pageToken: page.url.searchParams.get('org_page') ?? '' })}
		rows={3}
	>
		{#snippet children(organization)}
			{#if organization !== null}
				<section>
					<Stack gap={5}>
						<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
							<Stack gap={2}>
								<h2>{m.group_roles_organization()}</h2>
								<p class="description">{m.group_roles_organization_description()}</p>
							</Stack>
							{#if mayGrantOrganization && organizationRoles.length > 0}
								<FormDialog
									form={grantOrganization}
									label={m.grant_create()}
									title={m.group_roles_grant_organization_title({ group: group.name })}
									submit={m.grant_create()}
									kind="primary"
									size="field"
									icon={Add}
								>
									<RoleField id="organization-role" field={grantOrganization.fields.role_id} roles={organizationRoles} />
									<WindowFields id="organization" fields={grantOrganization.fields} />
								</FormDialog>
							{/if}
						</Stack>
						{#if organization.grants.length === 0}
							{@render none()}
						{:else}
							<DataTable headers={organizationHeaders} rows={organization.grants} size="short">
								<svelte:fragment slot="cell" let:row={grant} let:cell let:rowIndex={i}>
									{#if cell.key === 'roleName'}
										{@render role(grant)}
									{:else if cell.key === 'window'}
										<WindowText window={grant.window} />
									{:else if cell.key === 'actions'}
										{@const setWindow = setGroupOrganizationGrantWindow.for(grant.id)}
										{@const revoke = revokeGroupOrganizationRole.for(grant.id)}
										<div class="actions">
											<FormDialog
												form={setWindow}
												label={m.window_edit()}
												title={m.window_edit_title({ name: grant.roleName })}
												submit={m.save()}
												kind="ghost"
											>
												<input {...setWindow.fields.group_id.as('hidden', group.id)} />
												<input {...setWindow.fields.role_id.as('hidden', grant.roleId)} />
												<WindowFields id="organization-window-{i}" fields={setWindow.fields} window={grant.window} />
											</FormDialog>
											<ConfirmForm
												form={revoke}
												label={m.grant_revoke()}
												title={m.grant_revoke_title({ role: grant.roleName, holder: group.name })}
												description={m.grant_revoke_description()}
												kind="danger-ghost"
											>
												<input {...revoke.fields.group_id.as('hidden', group.id)} />
												<input {...revoke.fields.role_id.as('hidden', grant.roleId)} />
											</ConfirmForm>
										</div>
									{/if}
								</svelte:fragment>
							</DataTable>
						{/if}
						<Pager next={organization.nextPage} param="org_page" />
					</Stack>
				</section>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.description {
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-01-font-size);
		line-height: var(--cds-body-01-line-height);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
