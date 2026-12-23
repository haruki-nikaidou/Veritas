<script lang="ts">
	import { DataTable, Link, Stack, Tag } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Checkmark from 'carbon-icons-svelte/lib/Checkmark.svelte';
	import { resolve } from '$app/paths';
	import { can } from '#lib/abilities.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import RoleFormFields from '#lib/components/role-form-fields.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createRole, roleMatrices } from '#lib/roles.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const TITLES = { organization: m.scope_organization, group: m.scope_group };

	type Matrix = Awaited<ReturnType<typeof roleMatrices>>[number];
	type Permission = Matrix['permissions'][number];
	/** A permission's row: `index` is its place in each role's `grants`. */
	type Row = Permission & { id: string; index: number };

	/** The permission column, then one column per role, keyed by the role's ID. */
	function headersOf(matrix: Matrix): DataTableHeader<Row>[] {
		const headers: DataTableHeader<Row>[] = [{ key: 'name', value: m.role_permission() }];
		for (const role of matrix.roles) headers.push({ key: role.id, value: role.name, sort: false });
		return headers;
	}

	function rowsOf(matrix: Matrix): Row[] {
		const rows: Row[] = [];
		for (const [index, permission] of matrix.permissions.entries()) rows.push({ ...permission, id: permission.name, index });
		return rows;
	}
</script>

<PageTitle parts={[m.admin_roles(), m.nav_admin()]} />

<Stack gap={7}>
	<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
		<h1>{m.admin_roles()}</h1>
		{#if can(data.abilities, 'membership.roles.write')}
			<FormDialog
				form={createRole}
				label={m.role_create()}
				title={m.role_create()}
				description={m.role_create_description()}
				submit={m.role_create()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<FormSelect
					id="create-scope"
					name={createRole.fields.scope.as('text').name}
					value="organization"
					labelText={m.grant_scope()}
					items={[
						{ value: 'organization', label: m.scope_organization() },
						{ value: 'group', label: m.scope_group() }
					]}
				/>
				<RoleFormFields id="create" fields={createRole.fields} />
			</FormDialog>
		{/if}
	</Stack>

	<Deferred value={roleMatrices()} rows={8}>
		{#snippet children(matrices)}
			<Stack gap={9}>
				{#each matrices as matrix (matrix.scope)}
					{@const roles = new Map(matrix.roles.map((role) => [role.id, role]))}
					<section>
						<Stack gap={5}>
							<h2>{TITLES[matrix.scope]()}</h2>
							<DataTable headers={headersOf(matrix)} rows={rowsOf(matrix)} size="short">
								<svelte:fragment slot="cellHeader" let:header>
									{@const role = roles.get(header.key)}
									{#if role}
										<span class="role">
											<Link href={resolve('/(admin)/admin/roles/[id]', { id: role.id })}>{role.name}</Link>
											{#if role.builtIn}
												<Tag type="outline" size="sm">{m.role_built_in()}</Tag>
											{/if}
										</span>
									{:else}
										{header.value}
									{/if}
								</svelte:fragment>
								<svelte:fragment slot="cell" let:row let:cell>
									{@const role = roles.get(cell.key)}
									{#if role}
										{#if role.grants[row.index]}
											<Checkmark aria-label={m.role_grants_permission()} />
										{/if}
									{:else}
										<span class="permission">
											<code>{row.name}</code>
											<span class="muted">{row.description}</span>
										</span>
									{/if}
								</svelte:fragment>
							</DataTable>
						</Stack>
					</section>
				{/each}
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

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.role {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-02);
	}

	.permission {
		display: flex;
		flex-direction: column;
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.muted {
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		line-height: var(--cds-label-01-line-height);
	}
</style>
