<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconShield } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import Pager from '#lib/components/pager.svelte';
	import RoleFormFields from '#lib/components/role-form-fields.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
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

	// Grants show in the list of holders: their forms toast only why one was refused.
	toastForm(() => update, () => m.role_updated());
</script>

<div class="flex flex-col gap-8">
	<div class="flex flex-wrap items-center gap-3">
		<h1 class="text-2xl font-semibold">{role.name}</h1>
		<Badge variant="secondary">{role.scope === 'group' ? m.scope_group() : m.scope_organization()}</Badge>
		{#if !role.editable}<Badge variant="outline">{m.role_built_in()}</Badge>{/if}
		{#if mayEdit}
			<div class="ms-auto">
				<ConfirmForm
					form={deleteRole.for(role.id)}
					label={m.role_delete()}
					title={m.role_delete_title({ role: role.name })}
					description={m.role_delete_description()}
				/>
			</div>
		{/if}
	</div>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.role_permissions()}</h2></Card.Title>
			{#if role.description}
				<Card.Description>{role.description}</Card.Description>
			{/if}
		</Card.Header>
		<Card.Content>
			{#if role.privileged}
				<p class="text-sm text-muted-foreground">{m.role_privileged_permissions()}</p>
			{:else}
				<form {...update.enhance(keepValues)}>
					<Field.FieldGroup>
						{#if mayEdit}
							<RoleFormFields id="role" fields={update.fields} {role} />
						{/if}
						<Field.FieldSet>
							<Field.FieldLegend variant="label">{m.role_permissions()}</Field.FieldLegend>
							<Field.FieldGroup class="gap-3">
								{#each permissions as permission (permission.name)}
									<Field.Field orientation="horizontal">
										<Checkbox
											id="permission-{permission.name}"
											name={update.fields.permissions.as('checkbox', permission.name).name}
											value={permission.name}
											checked={role.permissions.includes(permission.name)}
											disabled={!mayEdit}
										/>
										<Field.FieldContent>
											<Field.FieldLabel for="permission-{permission.name}">
												<code class="text-xs">{permission.name}</code>
											</Field.FieldLabel>
											<Field.FieldDescription>{permission.description}</Field.FieldDescription>
										</Field.FieldContent>
									</Field.Field>
								{/each}
							</Field.FieldGroup>
						</Field.FieldSet>
						{#if mayEdit}
							<Button type="submit" class="self-start">{m.save()}</Button>
						{/if}
					</Field.FieldGroup>
				</form>
			{/if}
		</Card.Content>
	</Card.Root>

	{#if role.scope === 'group'}
		<p class="text-muted-foreground">{m.role_group_grants_elsewhere()}</p>
	{:else}
		<Deferred value={roleHolders({ roleId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
			{#snippet children(holders)}
				{#if holders !== null}
					<section class="flex flex-col gap-4">
						<div class="flex flex-wrap items-center gap-3">
							<h2 class="text-xl font-semibold">{m.role_holders()}</h2>
							{#if mayGrant}
								<div class="ms-auto flex gap-2">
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
								</div>
							{/if}
						</div>
						{#if holders.grants.length === 0}
							<Empty.Root class="border border-dashed">
								<Empty.Header>
									<Empty.Media variant="icon"><IconShield /></Empty.Media>
									<Empty.Title>{m.grants_none()}</Empty.Title>
								</Empty.Header>
							</Empty.Root>
						{:else}
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head>{m.grant_holder()}</Table.Head>
										<Table.Head>{m.window_legend()}</Table.Head>
										{#if mayGrant}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each holders.grants as grant, i (grant.id)}
										<Table.Row>
											<Table.Cell>
												{#if grant.holder?.kind === 'group'}
													<a
														href={resolve('/(admin)/admin/groups/[id]', { id: grant.holder.id })}
														class="font-medium underline-offset-4 hover:underline"
													>
														{grant.holder.name}
													</a>
													<Badge variant="outline">{m.grant_group()}</Badge>
												{:else}
													<SubjectName subject={grant.holder} />
												{/if}
											</Table.Cell>
											<Table.Cell><WindowText window={grant.window} /></Table.Cell>
											{#if mayGrant && grant.holder !== null}
												{@const holder = grant.holder}
												{@const setWindow = setRoleGrantWindow.for(grant.id)}
												{@const revoke = revokeRoleGrant.for(grant.id)}
												<Table.Cell>
													<div class="flex justify-end gap-2">
														{#if !role.privileged}
															<FormDialog
																form={setWindow}
																label={m.window_edit()}
																title={m.window_edit_title({ name: holder.name })}
																submit={m.save()}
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
														>
															<input {...revoke.fields.role_id.as('hidden', role.id)} />
															<input {...revoke.fields.subject_kind.as('hidden', holder.kind)} />
															<input {...revoke.fields.subject_id.as('hidden', holder.id)} />
														</ConfirmForm>
													</div>
												</Table.Cell>
											{/if}
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						{/if}
						<Pager next={holders.nextPage} />
					</section>
				{/if}
			{/snippet}
		</Deferred>
	{/if}
</div>
