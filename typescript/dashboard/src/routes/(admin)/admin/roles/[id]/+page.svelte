<script lang="ts">
	import { Button, Checkbox, DataTable, EmptyState, FormGroup, Link, Stack, Tag, Tile } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Security from 'carbon-icons-svelte/lib/Security.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import RoleFormFields from '#lib/components/role-form-fields.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import {
		deleteRole,
		grantRoleToGroup,
		grantRoleToMember,
		grantRoleToServiceAccount,
		revokeRoleGrant,
		roleDetails,
		roleHolders,
		setRoleGrantWindow,
		updateRole
	} from '#lib/roles.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const { role, permissions } = $derived(await roleDetails(params.id));
	const mayEdit = $derived(role.editable && can(data.abilities, 'membership.roles.write'));
	const mayGrant = $derived(can(data.abilities, 'membership.grants.write'));
	const update = $derived(updateRole.for(params.id));
	const grantMember = $derived(grantRoleToMember.for(params.id));
	const grantServiceAccount = $derived(grantRoleToServiceAccount.for(params.id));
	const grantGroup = $derived(grantRoleToGroup.for(params.id));

	type Grant = NonNullable<Awaited<ReturnType<typeof roleHolders>>>['grants'][number];

	const headers = $derived.by(() => {
		const all: DataTableHeader<Grant>[] = [
			{ key: 'holder', value: m.grant_holder() },
			{ key: 'window', value: m.window_legend() }
		];
		return mayGrant ? [...all, { key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const] : all;
	});

	// Grants show in the list of holders: their forms toast only why one was refused.
	toastForm(() => update, () => m.role_updated());
</script>

<PageTitle parts={[role.name, m.admin_roles()]} />

<Stack gap={7}>
	<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
		<span class="title">
			<h1>{role.name}</h1>
			<Tag type="cool-gray" size="sm">{role.scope === 'group' ? m.scope_group() : m.scope_organization()}</Tag>
			{#if !role.editable}<Tag type="outline" size="sm">{m.role_built_in()}</Tag>{/if}
		</span>
		{#if mayEdit}
			<ConfirmForm
				form={deleteRole.for(role.id)}
				label={m.role_delete()}
				title={m.role_delete_title({ role: role.name })}
				description={m.role_delete_description()}
				size="field"
			/>
		{/if}
	</Stack>

	<Tile>
		<Stack gap={6}>
			<Stack gap={2}>
				<h2>{m.role_permissions()}</h2>
				{#if role.description}
					<p class="muted">{role.description}</p>
				{/if}
			</Stack>
			{#if role.privileged}
				<p class="muted">{m.role_privileged_permissions()}</p>
			{:else}
				<form {...update.enhance(keepValues)}>
					<Stack gap={6}>
						{#if mayEdit}
							<RoleFormFields id="role" fields={update.fields} {role} />
						{/if}
						<FormGroup legendText={m.role_permissions()} noMargin>
							{#each permissions as permission (permission.name)}
								<Checkbox
									id="permission-{permission.name}"
									name={update.fields.permissions.as('checkbox', permission.name).name}
									value={permission.name}
									checked={role.permissions.includes(permission.name)}
									disabled={!mayEdit}
									helperText={permission.description}
								>
									<svelte:fragment slot="labelChildren"><code>{permission.name}</code></svelte:fragment>
								</Checkbox>
							{/each}
						</FormGroup>
						{#if mayEdit}
							<div>
								<Button type="submit">{m.save()}</Button>
							</div>
						{/if}
					</Stack>
				</form>
			{/if}
		</Stack>
	</Tile>

	{#if role.scope === 'group'}
		<p class="muted">{m.role_group_grants_elsewhere()}</p>
	{:else}
		<Deferred value={roleHolders({ roleId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
			{#snippet children(holders)}
				{#if holders !== null}
					<section>
						<Stack gap={5}>
							<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
								<h2>{m.role_holders()}</h2>
								{#if mayGrant}
									<Stack orientation="horizontal" gap={3} wrap="wrap">
										<!-- Naming the member takes a member lookup: `membership.members.read`. -->
										{#if can(data.abilities, 'membership.members.read')}
											<FormDialog
												form={grantMember}
												label={m.role_grant_member()}
												title={m.role_grant_member_title({ role: role.name })}
												description={role.privileged ? m.role_privileged_grant() : undefined}
												submit={m.grant_create()}
											>
												<UsernameField id="grant-username" field={grantMember.fields.username} />
												{#if !role.privileged}
													<WindowFields id="grant-member" fields={grantMember.fields} />
												{/if}
											</FormDialog>
										{/if}
										{#if !role.privileged && can(data.abilities, 'membership.service_accounts.read')}
											<FormDialog
												form={grantServiceAccount}
												label={m.role_grant_service_account()}
												title={m.role_grant_service_account_title({ role: role.name })}
												submit={m.grant_create()}
											>
												<UsernameField
													id="grant-service-account-username"
													field={grantServiceAccount.fields.username}
													kind="service_account"
												/>
												<WindowFields id="grant-service-account" fields={grantServiceAccount.fields} />
											</FormDialog>
										{/if}
										{#if !role.privileged}
											<FormDialog
												form={grantGroup}
												label={m.role_grant_group()}
												title={m.role_grant_group_title({ role: role.name })}
												description={m.group_roles_organization_description()}
												submit={m.grant_create()}
											>
												<GroupField name={grantGroup.fields.group_id.as('text').name} label={m.grant_group()} />
												<WindowFields id="grant-group" fields={grantGroup.fields} />
											</FormDialog>
										{/if}
									</Stack>
								{/if}
							</Stack>
							{#if holders.grants.length === 0}
								<EmptyState size="sm" titleText={m.grants_none()}>
									<svelte:fragment slot="illustration"><Security size={32} /></svelte:fragment>
								</EmptyState>
							{:else}
								<DataTable {headers} rows={holders.grants} size="short">
									<svelte:fragment slot="cell" let:row={grant} let:cell let:rowIndex={i}>
										{#if cell.key === 'holder'}
											{#if grant.holder?.kind === 'group'}
												<span class="holder">
													<Link href={resolve('/(admin)/admin/groups/[id]', { id: grant.holder.id })}>
														{grant.holder.name}
													</Link>
													<Tag type="outline" size="sm">{m.grant_group()}</Tag>
												</span>
											{:else}
												<SubjectName subject={grant.holder} />
											{/if}
										{:else if cell.key === 'window'}
											<WindowText window={grant.window} />
										{:else if cell.key === 'actions' && grant.holder !== null}
											{@const holder = grant.holder}
											{@const setWindow = setRoleGrantWindow.for(grant.id)}
											{@const revoke = revokeRoleGrant.for(grant.id)}
											<div class="actions">
												{#if !role.privileged}
													<FormDialog
														form={setWindow}
														label={m.window_edit()}
														title={m.window_edit_title({ name: holder.name })}
														submit={m.save()}
														kind="ghost"
													>
														<input {...setWindow.fields.role_id.as('hidden', role.id)} />
														<input {...setWindow.fields.subject_kind.as('hidden', holder.kind)} />
														<input {...setWindow.fields.subject_id.as('hidden', holder.id)} />
														<WindowFields id="window-{i}" fields={setWindow.fields} window={grant.window} />
													</FormDialog>
												{/if}
												<ConfirmForm
													form={revoke}
													label={m.grant_revoke()}
													title={m.grant_revoke_title({ role: role.name, holder: holder.name })}
													description={m.grant_revoke_description()}
													kind="danger-ghost"
												>
													<input {...revoke.fields.role_id.as('hidden', role.id)} />
													<input {...revoke.fields.subject_kind.as('hidden', holder.kind)} />
													<input {...revoke.fields.subject_id.as('hidden', holder.id)} />
												</ConfirmForm>
											</div>
										{/if}
									</svelte:fragment>
								</DataTable>
							{/if}
							<Pager next={holders.nextPage} />
						</Stack>
					</section>
				{/if}
			{/snippet}
		</Deferred>
	{/if}
</Stack>

<style>
	.title,
	.holder {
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

	.muted {
		color: var(--cds-text-secondary);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
