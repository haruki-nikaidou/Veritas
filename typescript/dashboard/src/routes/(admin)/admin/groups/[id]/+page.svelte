<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconHierarchy2 } from '@tabler/icons-svelte';
	import { can, canInGroup } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import GroupFormFields from '#lib/components/group-form-fields.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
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

	toastForm(() => update, () => m.group_updated());
</script>

<div class="flex flex-col gap-8">
	<div class="flex flex-wrap gap-2">
		{#if mayInvite}
			<Button href={`${resolve('/(admin)/admin/invitations/new')}?group=${group.id}`} variant="outline" size="sm">
				{m.group_invite_link()}
			</Button>
		{/if}
		{#if mayDecide}
			<Button href={`${resolve('/(admin)/admin/join-requests')}?group=${group.id}`} variant="outline" size="sm">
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
	</div>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.group_details()}</h2></Card.Title>
		</Card.Header>
		<Card.Content>
			{#if mayWrite}
				<form {...update.enhance(keepValues)}>
					<Field.FieldGroup>
						<GroupFormFields id="group" fields={update.fields} {group} />
						<Field.Field orientation="horizontal">
							<Switch
								id="accepts"
								name={update.fields.accepts_join_requests.as('checkbox').name}
								checked={group.acceptsJoinRequests}
							/>
							<Field.FieldLabel for="accepts">{m.group_accepts_join_requests()}</Field.FieldLabel>
						</Field.Field>
						<Button type="submit" class="self-start">{m.save()}</Button>
					</Field.FieldGroup>
				</form>
			{:else}
				<dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
					<dt class="text-muted-foreground">{m.group_description()}</dt>
					<dd>{group.description || '—'}</dd>
					<dt class="text-muted-foreground">{m.group_accepts_join_requests()}</dt>
					<dd>{group.acceptsJoinRequests ? m.yes() : m.no()}</dd>
				</dl>
			{/if}
		</Card.Content>
	</Card.Root>

	<section class="flex flex-col gap-3">
		<div class="flex items-center gap-3">
			<h2 class="text-xl font-semibold">{m.group_subgroups()}</h2>
			{#if mayWrite}
				<div class="ms-auto">
					<FormDialog
						form={createGroup}
						label={m.group_create_child()}
						title={m.group_create_child()}
						description={m.group_create_child_description({ group: group.name })}
						submit={m.group_create()}
					>
						<input {...createGroup.fields.parent_id.as('hidden', group.id)} />
						<GroupFormFields id="child" fields={createGroup.fields} />
					</FormDialog>
				</div>
			{/if}
		</div>
		<Deferred value={subgroups({ groupId: group.id, pageToken: page.url.searchParams.get('page') ?? '' })}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-2">
					{#each { length: 3 }, row (row)}
						<Skeleton class="h-16 w-full" />
					{/each}
				</div>
			{/snippet}
			{#snippet children({ groups, nextPage })}
				{#if groups.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconHierarchy2 /></Empty.Media>
							<Empty.Title>{m.group_subgroups_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Item.Group>
						{#each groups as subgroup (subgroup.id)}
							<Item.Root variant="outline" size="sm">
								{#snippet child({ props })}
									<a href={resolve('/(admin)/admin/groups/[id]', { id: subgroup.id })} {...props}>
										<Item.Media variant="icon"><IconHierarchy2 /></Item.Media>
										<Item.Content>
											<Item.Title>{subgroup.name}</Item.Title>
											<Item.Description>{subgroup.slug}</Item.Description>
										</Item.Content>
									</a>
								{/snippet}
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}
				<Pager next={nextPage} />
			{/snippet}
		</Deferred>
	</section>
</div>
