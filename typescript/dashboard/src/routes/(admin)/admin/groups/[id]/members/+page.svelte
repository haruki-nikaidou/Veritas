<script lang="ts">
	import { page } from '$app/state';
	import { IconUsers } from '@tabler/icons-svelte';
	import { can, canInGroup } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import Pager from '#lib/components/pager.svelte';
	import SubjectName from '#lib/components/subject-name.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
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
</script>

<!-- The list shows what changed: the forms toast only why one was refused. -->
<section class="flex flex-col gap-4">
	<div class="flex items-center gap-3">
		<h2 class="text-xl font-semibold">{m.group_tab_members()}</h2>
		{#if mayWrite}
			<div class="ms-auto">
				<FormDialog
					form={add}
					label={m.group_member_add()}
					title={m.group_member_add_title({ group: group.name })}
					submit={m.group_member_add()}
					variant="default"
				>
					<UsernameField id="add-username" field={add.fields.username} />
					<WindowFields id="add" fields={add.fields} />
				</FormDialog>
			</div>
		{/if}
	</div>

	<Deferred value={groupMembers({ groupId: params.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
		{#snippet children({ memberships, nextPage })}
			{#if memberships.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconUsers /></Empty.Media>
						<Empty.Title>{m.group_members_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.members_name()}</Table.Head>
							<Table.Head>{m.window_legend()}</Table.Head>
							<Table.Head>{m.group_member_since()}</Table.Head>
							{#if mayWrite}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each memberships as membership, i (membership.subject?.id ?? i)}
							<Table.Row>
								<Table.Cell><SubjectName subject={membership.subject} /></Table.Cell>
								<Table.Cell><WindowText window={membership.window} /></Table.Cell>
								<Table.Cell class="text-muted-foreground">
									{membership.createdAt ? formatDate(membership.createdAt) : ''}
								</Table.Cell>
								{#if mayWrite && membership.subject !== null}
									{@const subject = membership.subject}
									{@const key = `${subject.kind}:${subject.id}`}
									{@const setWindow = setGroupMembershipWindow.for(key)}
									{@const remove = removeGroupMember.for(key)}
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<FormDialog
												form={setWindow}
												label={m.window_edit()}
												title={m.window_edit_title({ name: subject.name })}
												submit={m.save()}
											>
												<input {...setWindow.fields.group_id.as('hidden', group.id)} />
												<input {...setWindow.fields.subject_kind.as('hidden', subject.kind)} />
												<input {...setWindow.fields.subject_id.as('hidden', subject.id)} />
												<WindowFields id="window-{i}" fields={setWindow.fields} window={membership.window} />
											</FormDialog>
											<ConfirmForm
												form={remove}
												label={m.group_member_remove()}
												title={m.group_member_remove_title({ name: subject.name, group: group.name })}
												description={m.group_member_remove_description()}
											>
												<input {...remove.fields.group_id.as('hidden', group.id)} />
												<input {...remove.fields.subject_kind.as('hidden', subject.kind)} />
												<input {...remove.fields.subject_id.as('hidden', subject.id)} />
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
