<script lang="ts">
	import { EmptyState, Link, Stack } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import TreeView from 'carbon-icons-svelte/lib/TreeView.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { can } from '#lib/abilities.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import GroupFormFields from '#lib/components/group-form-fields.svelte';
	import GroupTreeNode from '#lib/components/group-tree-node.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { createGroup, groupChildren } from '#lib/groups.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.admin_groups(), m.nav_admin()]} />

<Stack gap={7}>
	<Stack orientation="horizontal" gap={5} align="center" justify="space-between" wrap="wrap">
		<h1>{m.admin_groups()}</h1>
		{#if can(data.abilities, 'membership.groups.write')}
			<FormDialog
				form={createGroup}
				label={m.group_create()}
				title={m.group_create()}
				description={m.group_create_top_description()}
				submit={m.group_create()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<GroupFormFields id="create" fields={createGroup.fields} />
			</FormDialog>
		{/if}
	</Stack>

	<!-- The top of the tree of groups the member may read; the tree opens from there. -->
	<Deferred value={groupChildren({ parentId: null, pageToken: page.url.searchParams.get('page') ?? '' })}>
		{#snippet children(roots)}
			<Stack gap={5}>
				{#if roots.groups.length === 0}
					<EmptyState titleText={m.groups_admin_none()} headingLevel={2}>
						<svelte:fragment slot="illustration"><TreeView size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<ul>
						{#each roots.groups as group (group.id)}
							<GroupTreeNode {group}>
								{#snippet item(group)}
									<Link href={resolve('/(admin)/admin/groups/[id]', { id: group.id })}>{group.name}</Link>
									<span class="slug">{group.slug}</span>
								{/snippet}
							</GroupTreeNode>
						{/each}
					</ul>
				{/if}
				<Pager next={roots.next} />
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

	.slug {
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
		line-height: var(--cds-body-compact-01-line-height);
	}
</style>
