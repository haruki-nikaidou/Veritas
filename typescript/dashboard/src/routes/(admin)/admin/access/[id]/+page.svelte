<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		Breadcrumb,
		BreadcrumbItem,
		Button,
		Checkbox,
		EmptyState,
		FormGroup,
		FormHelperText,
		Heading,
		Stack,
		Tag,
		Toggle
	} from 'carbon-components-svelte';
	import Close from 'carbon-icons-svelte/lib/Close.svelte';
	import Security from 'carbon-icons-svelte/lib/Security.svelte';
	import TreeView from 'carbon-icons-svelte/lib/TreeView.svelte';
	import { can } from '#lib/abilities.js';
	import { applicationAccess, setApplicationAccess } from '#lib/access.remote.js';
	import { formatDate } from '#lib/admin.js';
	import GroupPicker from '#lib/components/group-picker.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const access = $derived(await applicationAccess(params.id));
	const save = $derived(setApplicationAccess.for(access.application.id));
	const mayWrite = $derived(can(data.abilities, 'membership.access_rules.write'));
	/** The groups the form will save; picking and removing change it before saving. */
	let groups = $derived(access.rule.groups);

	toastForm(
		() => save,
		() => m.access_saved()
	);
</script>

<PageTitle parts={[access.application.name, m.admin_access()]} />

<Stack gap={7}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/access')}>{m.admin_access()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props}>{access.application.name}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<Stack gap={3}>
		<Heading type="heading-04">{access.application.name}</Heading>
		<p class="owner">
			{m.access_owner()}
			<SubjectName subject={access.rule.owner} />
			{#if access.rule.updatedAt}
				· {m.access_updated({ date: formatDate(access.rule.updatedAt) })}
			{/if}
		</p>
	</Stack>

	<form {...save.enhance(keepValues)}>
		<Stack gap={7}>
			<!-- No on/off text beside the switch: the label and hint say what it does. -->
			<Toggle
				id="everyone"
				name={save.fields.everyone.as('checkbox').name}
				toggled={access.rule.everyone}
				labelText={m.access_everyone()}
				helperText={m.access_everyone_hint()}
				labelA=""
				labelB=""
				disabled={!mayWrite}
			/>

			<FormGroup legendText={m.access_groups()} noMargin>
				<Stack gap={4}>
					<FormHelperText>{m.access_groups_hint()}</FormHelperText>
					{#if groups.length === 0}
						<EmptyState size="sm" titleText={m.access_groups_none()}>
							<svelte:fragment slot="illustration"><TreeView size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ul class="items">
							{#each groups as group (group.id)}
								<li>
									<input type="hidden" name={save.fields.group_ids.as('checkbox', group.id).name} value={group.id} />
									<TreeView />
									<span class="name">{group.name}</span>
									{#if mayWrite}
										<Button
											type="button"
											kind="ghost"
											size="small"
											icon={Close}
											iconDescription={m.access_group_remove({ group: group.name })}
											onclick={() => (groups = groups.filter(({ id }) => id !== group.id))}
										/>
									{/if}
								</li>
							{/each}
						</ul>
					{/if}
					{#if mayWrite}
						<div>
							<GroupPicker
								label={m.access_group_add()}
								onselect={(picked) => {
									if (picked !== null && !groups.some(({ id }) => id === picked.id)) {
										groups = [...groups, { id: picked.id, name: picked.name }];
									}
								}}
							/>
						</div>
					{/if}
				</Stack>
			</FormGroup>

			<FormGroup legendText={m.access_roles()} noMargin>
				<Stack gap={4}>
					<FormHelperText>{m.access_roles_hint()}</FormHelperText>
					{#if access.roles === null}
						{#if access.rule.roleIds.length === 0}
							<EmptyState size="sm" titleText={m.access_roles_none()}>
								<svelte:fragment slot="illustration"><Security size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							<ul class="items">
								{#each access.rule.roleIds as roleId (roleId)}
									<li>
										<input type="hidden" name={save.fields.role_ids.as('checkbox', roleId).name} value={roleId} />
										<Security />
										<code class="name">{roleId}</code>
									</li>
								{/each}
							</ul>
						{/if}
					{:else}
						<div>
							{#each access.roles as role (role.id)}
								<Checkbox
									id="role-{role.id}"
									name={save.fields.role_ids.as('checkbox', role.id).name}
									value={role.id}
									checked={access.rule.roleIds.includes(role.id)}
									disabled={!mayWrite}
								>
									<svelte:fragment slot="labelChildren">
										{role.name}
										<Tag size="sm" type="outline">
											{role.scope === 'group' ? m.scope_group() : m.scope_organization()}
										</Tag>
									</svelte:fragment>
								</Checkbox>
							{/each}
						</div>
					{/if}
				</Stack>
			</FormGroup>

			{#if mayWrite}
				<div><Button type="submit">{m.save()}</Button></div>
			{/if}
		</Stack>
	</form>
</Stack>

<style>
	.owner {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
		line-height: var(--cds-body-compact-01-line-height);
	}

	.items {
		display: flex;
		flex-direction: column;
		border-block-start: 1px solid var(--cds-border-subtle);
	}

	.items li {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-04);
		min-block-size: var(--cds-spacing-08);
		padding-inline-start: var(--cds-spacing-04);
		border-block-end: 1px solid var(--cds-border-subtle);
		background: var(--cds-layer);
	}

	.name {
		flex: 1;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}
</style>
