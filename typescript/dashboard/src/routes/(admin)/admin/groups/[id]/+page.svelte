<script lang="ts">
	import {
		Button,
		DataTable,
		EmptyState,
		Link,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow,
		Tile,
		Toggle
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import TreeView from 'carbon-icons-svelte/lib/TreeView.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can, canInGroup } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import GroupFormFields from '#lib/components/group-form-fields.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { createGroup, deleteGroup, groupDetails, moveGroup, subgroups, updateGroup } from '#lib/groups.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const details = $derived(await groupDetails(params.id));
	const group = $derived(details.group);
	const mayWrite = $derived(
		can(data.abilities, 'membership.groups.write') ||
			canInGroup(data.abilities, 'membership.group.write', details.path)
	);
	const mayInvite = $derived(can(data.abilities, 'membership.members.write'));
	const mayDecide = $derived(
		can(data.abilities, 'membership.groups.write') ||
			canInGroup(data.abilities, 'membership.group.members.write', details.path)
	);
	const parent = $derived(details.ancestors.at(-1));
	const update = $derived(updateGroup.for(params.id));

	const headers = [
		{ key: 'name', value: m.group_name() },
		{ key: 'slug', value: m.group_slug() }
	] as const;

	toastForm(() => update, () => m.group_updated());
</script>

<PageTitle parts={[group.name, m.admin_groups()]} />

<Stack gap={7}>
	<Stack orientation="horizontal" gap={3} wrap="wrap">
		{#if mayInvite}
			<Button href={`${resolve('/(admin)/admin/invitations/new')}?group=${group.id}`} kind="tertiary" size="small">
				{m.group_invite_link()}
			</Button>
		{/if}
		{#if mayDecide}
			<Button href={`${resolve('/(admin)/admin/join-requests')}?group=${group.id}`} kind="tertiary" size="small">
				{m.admin_join_requests()}
			</Button>
		{/if}
		{#if mayWrite}
			{@const move = moveGroup.for(group.id)}
			<FormDialog
				form={move}
				label={m.group_move()}
				title={m.group_move_title({ group: group.name })}
				submit={m.group_move()}
				success={() => m.group_moved()}
			>
				<GroupField
					name={move.fields.parent_id.as('text').name}
					label={m.group_move_to()}
					group={parent && parent.id === group.parentId
						? { id: parent.id, name: parent.name, slug: '' }
						: null}
					allowTop
					exclude={group.id}
				/>
			</FormDialog>
			<ConfirmForm
				form={deleteGroup.for(group.id)}
				label={m.group_delete()}
				title={m.group_delete_title({ group: group.name })}
				description={m.group_delete_description()}
			/>
		{/if}
	</Stack>

	<Tile>
		<Stack gap={6}>
			<h2>{m.group_details()}</h2>
			{#if mayWrite}
				<form {...update.enhance(keepValues)}>
					<Stack gap={6}>
						<GroupFormFields id="group" fields={update.fields} {group} />
						<Toggle
							id="accepts"
							name={update.fields.accepts_join_requests.as('checkbox').name}
							toggled={group.acceptsJoinRequests}
							labelText={m.group_accepts_join_requests()}
							labelA={m.no()}
							labelB={m.yes()}
						/>
						<div>
							<Button type="submit">{m.save()}</Button>
						</div>
					</Stack>
				</form>
			{:else}
				<StructuredList condensed flush>
					<StructuredListBody>
						<StructuredListRow>
							<StructuredListCell noWrap>{m.group_description()}</StructuredListCell>
							<StructuredListCell>{group.description || '—'}</StructuredListCell>
						</StructuredListRow>
						<StructuredListRow>
							<StructuredListCell noWrap>{m.group_accepts_join_requests()}</StructuredListCell>
							<StructuredListCell>{group.acceptsJoinRequests ? m.yes() : m.no()}</StructuredListCell>
						</StructuredListRow>
					</StructuredListBody>
				</StructuredList>
			{/if}
		</Stack>
	</Tile>

	<section>
		<Stack gap={5}>
			<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
				<h2>{m.group_subgroups()}</h2>
				{#if mayWrite}
					<FormDialog
						form={createGroup}
						label={m.group_create_child()}
						title={m.group_create_child()}
						description={m.group_create_child_description({ group: group.name })}
						submit={m.group_create()}
						icon={Add}
					>
						<input {...createGroup.fields.parent_id.as('hidden', group.id)} />
						<GroupFormFields id="child" fields={createGroup.fields} />
					</FormDialog>
				{/if}
			</Stack>
			<Deferred value={subgroups({ groupId: group.id, pageToken: page.url.searchParams.get('page') ?? '' })} rows={3}>
				{#snippet children({ groups, nextPage })}
					<Stack gap={5}>
						{#if groups.length === 0}
							<EmptyState size="sm" titleText={m.group_subgroups_none()}>
								<svelte:fragment slot="illustration"><TreeView size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							<DataTable {headers} rows={groups} size="short">
								<svelte:fragment slot="cell" let:row let:cell>
									{#if cell.key === 'name'}
										<Link href={resolve('/(admin)/admin/groups/[id]', { id: row.id })}>{row.name}</Link>
									{:else}
										<span class="muted">{cell.value}</span>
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
</Stack>

<style>
	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.muted {
		color: var(--cds-text-secondary);
	}
</style>
