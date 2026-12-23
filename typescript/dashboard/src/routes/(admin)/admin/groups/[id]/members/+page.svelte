<script lang="ts">
	import { DataTable, EmptyState, Stack } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import { page } from '$app/state';
	import { can, canInGroup } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import {
		addGroupMember,
		groupDetails,
		groupMembers,
		removeGroupMember,
		setGroupMembershipWindow
	} from '#lib/groups.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const { group, path } = $derived(await groupDetails(params.id));
	const mayWrite = $derived(
		can(data.abilities, 'membership.groups.write') ||
			canInGroup(data.abilities, 'membership.group.members.write', path)
	);
	const add = $derived(addGroupMember.for(params.id));

	type Membership = Awaited<ReturnType<typeof groupMembers>>['memberships'][number];
	type Row = Membership & { id: string; index: number };

	const headers = $derived.by(() => {
		const all: DataTableHeader<Row>[] = [
			{ key: 'subject', value: m.members_name() },
			{ key: 'window', value: m.window_legend() },
			{ key: 'createdAt', value: m.group_member_since() }
		];
		return mayWrite ? [...all, { key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const] : all;
	});

	/** Table rows: a membership whose subject is gone still shows, keyed by its place. */
	function rowsOf(memberships: Membership[]): Row[] {
		const rows: Row[] = [];
		for (const [index, membership] of memberships.entries()) {
			const subject = membership.subject;
			rows.push({ ...membership, id: subject ? `${subject.kind}:${subject.id}` : `gone:${index}`, index });
		}
		return rows;
	}
</script>

<PageTitle parts={[m.group_tab_members(), group.name]} />

<!-- The list shows what changed: the forms toast only why one was refused. -->
<section>
	<Stack gap={5}>
		<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
			<h2>{m.group_tab_members()}</h2>
			{#if mayWrite}
				<FormDialog
					form={add}
					label={m.group_member_add()}
					title={m.group_member_add_title({ group: group.name })}
					submit={m.group_member_add()}
					kind="primary"
					size="field"
					icon={Add}
				>
					<UsernameField id="add-username" field={add.fields.username} />
					<WindowFields id="add" fields={add.fields} />
				</FormDialog>
			{/if}
		</Stack>

		<Deferred value={groupMembers({ groupId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
			{#snippet children({ memberships, nextPage })}
				<Stack gap={5}>
					{#if memberships.length === 0}
						<EmptyState size="sm" titleText={m.group_members_none()}>
							<svelte:fragment slot="illustration"><UserMultiple size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<DataTable {headers} rows={rowsOf(memberships)} size="short">
							<svelte:fragment slot="cell" let:row let:cell>
								{#if cell.key === 'subject'}
									<SubjectName subject={row.subject} />
								{:else if cell.key === 'window'}
									<WindowText window={row.window} />
								{:else if cell.key === 'createdAt'}
									<span class="muted">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
								{:else if cell.key === 'actions' && row.subject !== null}
									{@const subject = row.subject}
									{@const setWindow = setGroupMembershipWindow.for(row.id)}
									{@const remove = removeGroupMember.for(row.id)}
									<div class="actions">
										<FormDialog
											form={setWindow}
											label={m.window_edit()}
											title={m.window_edit_title({ name: subject.name })}
											submit={m.save()}
											kind="ghost"
										>
											<input {...setWindow.fields.group_id.as('hidden', group.id)} />
											<input {...setWindow.fields.subject_kind.as('hidden', subject.kind)} />
											<input {...setWindow.fields.subject_id.as('hidden', subject.id)} />
											<WindowFields id="window-{row.index}" fields={setWindow.fields} window={row.window} />
										</FormDialog>
										<ConfirmForm
											form={remove}
											label={m.group_member_remove()}
											title={m.group_member_remove_title({ name: subject.name, group: group.name })}
											description={m.group_member_remove_description()}
											kind="danger-ghost"
										>
											<input {...remove.fields.group_id.as('hidden', group.id)} />
											<input {...remove.fields.subject_kind.as('hidden', subject.kind)} />
											<input {...remove.fields.subject_id.as('hidden', subject.id)} />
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

<style>
	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.muted {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
