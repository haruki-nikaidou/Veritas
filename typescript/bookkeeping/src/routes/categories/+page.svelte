<script lang="ts">
	import { Button, ContainedList, EmptyState, Tab, TabContent, Tabs, Text, TextInput } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import CategoryIcon from 'carbon-icons-svelte/lib/Category.svelte';
	import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import Icon from '#lib/components/icon.svelte';
	import IconPicker from '#lib/components/icon-picker.svelte';
	import ListRow from '#lib/components/list-row.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import type { CategoryKind, CategoryView } from '#lib/books.js';
	import { categoryList, createCategory, deleteCategory, updateCategory } from '#lib/categories.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const categories = $derived(await categoryList());

	const KINDS: CategoryKind[] = ['expense', 'income'];
	let tab = $state<CategoryKind>('expense');

	/** What the category dialog does: add a top-level one, add a child, or edit one. */
	type Editing =
		| { mode: 'top'; kind: CategoryKind }
		| { mode: 'child'; parent: CategoryView }
		| { mode: 'edit'; category: CategoryView };
	let editing = $state<Editing | null>(null);
	let editOpen = $state(false);
	let deleting = $state<CategoryView | null>(null);
	let deleteOpen = $state(false);

	function open(next: Editing) {
		editing = next;
		editOpen = true;
	}

	const tops = (kind: CategoryKind) => categories.filter((c) => c.kind === kind && c.parentId === null);
	const children = (parent: CategoryView) => categories.filter((c) => c.parentId === parent.id);

	/** The form the dialog submits, a new category's or the edited one's, and its fields. */
	const edited = $derived(editing?.mode === 'edit' ? updateCategory.for(editing.category.id) : createCategory);
	const save: FormInstance<object> = $derived(edited);
	const fields = $derived(edited.fields);

	const dialogTitle = (e: Editing) =>
		e.mode === 'top'
			? m.category_add()
			: e.mode === 'child'
				? m.category_add_child({ parent: e.parent.name })
				: m.category_edit();
</script>

<PageTitle parts={[m.nav_categories()]} />

{#snippet row(category: CategoryView, child: boolean)}
	{#snippet media()}<Icon icon={category.icon} size="md" />{/snippet}
	{#snippet title()}{category.name}{/snippet}
	{#snippet actions()}
		{#if !child}
			<Button
				kind="ghost"
				size="small"
				icon={Add}
				iconDescription={m.category_add_child({ parent: category.name })}
				onclick={() => open({ mode: 'child', parent: category })}
			/>
		{/if}
		<Button
			kind="ghost"
			size="small"
			icon={Edit}
			iconDescription={m.edit()}
			onclick={() => open({ mode: 'edit', category })}
		/>
		{#if data.can.control}
			<Button
				kind="ghost"
				size="small"
				icon={TrashCan}
				iconDescription={m.delete()}
				onclick={() => {
					deleting = category;
					deleteOpen = true;
				}}
			/>
		{/if}
	{/snippet}
	<ListRow indent={child} {media} {title} {actions} />
{/snippet}

<Page size="md">
	<div class="title">
		<Text tag="h1" type="heading-05">{m.nav_categories()}</Text>
		<Button size="small" icon={Add} onclick={() => open({ mode: 'top', kind: tab })}>{m.category_add()}</Button>
	</div>
	<Tabs
		fullWidth
		bind:selected={() => KINDS.indexOf(tab), (index) => (tab = KINDS[index] ?? 'expense')}
	>
		<Tab label={m.kind_expense()} />
		<Tab label={m.kind_income()} />
		<svelte:fragment slot="content">
			{#each KINDS as kind (kind)}
				<TabContent>
					{#if tops(kind).length === 0}
						<EmptyState size="sm" headingLevel={2} titleText={m.category_none()}>
							<svelte:fragment slot="illustration"><CategoryIcon size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ContainedList>
							{#each tops(kind) as parent (parent.id)}
								{@render row(parent, false)}
								{#each children(parent) as child (child.id)}
									{@render row(child, true)}
								{/each}
							{/each}
						</ContainedList>
					{/if}
				</TabContent>
			{/each}
		</svelte:fragment>
	</Tabs>
</Page>

{#if editing !== null}
	{#key editing}
		<FormDialog
			form={save}
			title={dialogTitle(editing)}
			submit={m.save()}
			success={() => (editing?.mode === 'edit' ? m.done_category_updated() : m.done_category_created())}
			bind:open={editOpen}
		>
			{#if editing.mode === 'top'}
				<input {...createCategory.fields.kind.as('hidden', editing.kind)} />
			{:else if editing.mode === 'child'}
				<input {...createCategory.fields.parent_id.as('hidden', editing.parent.id)} />
			{/if}
			<TextInput
				id="category-name"
				{...fields.name.as('text', editing.mode === 'edit' ? editing.category.name : '')}
				labelText={m.category_name()}
				required
				maxlength={64}
				autocomplete="off"
			/>
			<IconPicker
				name={fields.icon.as('text').name}
				label={m.category_icon()}
				value={editing.mode === 'edit' ? editing.category.icon : 'tabler:dots'}
			/>
		</FormDialog>
	{/key}
{/if}

{#if deleting !== null}
	<ConfirmForm
		form={deleteCategory.for(deleting.id)}
		title={m.category_delete_title({ name: deleting.name })}
		description={m.category_delete_description()}
		confirm={m.delete()}
		success={() => m.done_category_deleted()}
		bind:open={deleteOpen}
	/>
{/if}

<style>
	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}
</style>
