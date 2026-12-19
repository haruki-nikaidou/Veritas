<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconShield } from '@tabler/icons-svelte';
	import { can, canInGroup } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import Pager from '#lib/components/pager.svelte';
	import RoleField from '#lib/components/role-field.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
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
</script>

<!-- The lists show what changed: the forms toast only why one was refused. -->

{#snippet role(grant: { roleId: string; roleName: string })}
	<a href={resolve('/(admin)/admin/roles/[id]', { id: grant.roleId })} class="font-medium underline-offset-4 hover:underline">
		{grant.roleName}
	</a>
{/snippet}

{#snippet none()}
	<Empty.Root class="border border-dashed">
		<Empty.Header>
			<Empty.Media variant="icon"><IconShield /></Empty.Media>
			<Empty.Title>{m.grants_none()}</Empty.Title>
		</Empty.Header>
	</Empty.Root>
{/snippet}

<div class="flex flex-col gap-8">
	<section class="flex flex-col gap-4">
		<div class="flex items-center gap-3">
			<div class="flex flex-col gap-1">
				<h2 class="text-xl font-semibold">{m.group_roles_members()}</h2>
				<p class="text-sm text-muted-foreground">{m.group_roles_members_description()}</p>
			</div>
			{#if mayGrantGroup && groupRoles.length > 0}
				<div class="ms-auto">
					<FormDialog
						form={grantGroup}
						label={m.grant_create()}
						title={m.group_roles_grant_title({ group: group.name })}
						submit={m.grant_create()}
						variant="default"
					>
						<UsernameField id="grant-username" field={grantGroup.fields.username} />
						<RoleField id="grant-role" field={grantGroup.fields.role_id} roles={groupRoles} />
						<WindowFields id="grant" fields={grantGroup.fields} />
					</FormDialog>
				</div>
			{/if}
		</div>
		<Deferred value={groupGrants({ groupId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
			{#snippet children({ grants, nextPage })}
				{#if grants.length === 0}
					{@render none()}
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.grant_role()}</Table.Head>
								<Table.Head>{m.grant_holder()}</Table.Head>
								<Table.Head>{m.window_legend()}</Table.Head>
								{#if mayGrantGroup}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each grants as grant, i (grant.id)}
								<Table.Row>
									<Table.Cell>{@render role(grant)}</Table.Cell>
									<Table.Cell><SubjectName subject={grant.subject} /></Table.Cell>
									<Table.Cell><WindowText window={grant.window} /></Table.Cell>
									{#if mayGrantGroup && grant.subject !== null}
										{@const subject = grant.subject}
										{@const setWindow = setGroupGrantWindow.for(grant.id)}
										{@const revoke = revokeGroupRole.for(grant.id)}
										{#snippet hidden(f: typeof setWindow | typeof revoke)}
											<input {...f.fields.group_id.as('hidden', group.id)} />
											<input {...f.fields.role_id.as('hidden', grant.roleId)} />
											<input {...f.fields.subject_kind.as('hidden', subject.kind)} />
											<input {...f.fields.subject_id.as('hidden', subject.id)} />
										{/snippet}
										<Table.Cell>
											<div class="flex justify-end gap-2">
												<FormDialog
													form={setWindow}
													label={m.window_edit()}
													title={m.window_edit_title({ name: `${grant.roleName} · ${subject.name}` })}
													submit={m.save()}
												>
													{@render hidden(setWindow)}
													<WindowFields id="group-window-{i}" fields={setWindow.fields} window={grant.window} />
												</FormDialog>
												<ConfirmForm
													form={revoke}
													label={m.grant_revoke()}
													title={m.grant_revoke_title({ role: grant.roleName, holder: subject.name })}
													description={m.grant_revoke_description()}
												>
													{@render hidden(revoke)}
												</ConfirmForm>
											</div>
										</Table.Cell>
									{/if}
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
				<Pager next={nextPage} />
			{/snippet}
		</Deferred>
	</section>

	<Deferred
		value={groupOrganizationGrants({ groupId: params.id, pageToken: page.url.searchParams.get('org_page') ?? '' })}
		rows={3}
	>
		{#snippet children(organization)}
			{#if organization !== null}
				<section class="flex flex-col gap-4">
					<div class="flex items-center gap-3">
						<div class="flex flex-col gap-1">
							<h2 class="text-xl font-semibold">{m.group_roles_organization()}</h2>
							<p class="text-sm text-muted-foreground">{m.group_roles_organization_description()}</p>
						</div>
						{#if mayGrantOrganization && organizationRoles.length > 0}
							<div class="ms-auto">
								<FormDialog
									form={grantOrganization}
									label={m.grant_create()}
									title={m.group_roles_grant_organization_title({ group: group.name })}
									submit={m.grant_create()}
									variant="default"
								>
									<RoleField id="organization-role" field={grantOrganization.fields.role_id} roles={organizationRoles} />
									<WindowFields id="organization" fields={grantOrganization.fields} />
								</FormDialog>
							</div>
						{/if}
					</div>
					{#if organization.grants.length === 0}
						{@render none()}
					{:else}
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.grant_role()}</Table.Head>
									<Table.Head>{m.window_legend()}</Table.Head>
									{#if mayGrantOrganization}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each organization.grants as grant, i (grant.id)}
									<Table.Row>
										<Table.Cell>{@render role(grant)}</Table.Cell>
										<Table.Cell><WindowText window={grant.window} /></Table.Cell>
										{#if mayGrantOrganization}
											{@const setWindow = setGroupOrganizationGrantWindow.for(grant.id)}
											{@const revoke = revokeGroupOrganizationRole.for(grant.id)}
											<Table.Cell>
												<div class="flex justify-end gap-2">
													<FormDialog
														form={setWindow}
														label={m.window_edit()}
														title={m.window_edit_title({ name: grant.roleName })}
														submit={m.save()}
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
													>
														<input {...revoke.fields.group_id.as('hidden', group.id)} />
														<input {...revoke.fields.role_id.as('hidden', grant.roleId)} />
													</ConfirmForm>
												</div>
											</Table.Cell>
										{/if}
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					{/if}
					<Pager next={organization.nextPage} param="org_page" />
				</section>
			{/if}
		{/snippet}
	</Deferred>
</div>
