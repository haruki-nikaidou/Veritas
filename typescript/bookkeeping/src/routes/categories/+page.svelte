<script lang="ts">
	import { IconCategory, IconPencil, IconPlus, IconTrash } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import Icon from '#lib/components/icon.svelte';
	import IconPicker from '#lib/components/icon-picker.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import type { CategoryKind, CategoryView } from '#lib/books.js';
	import { categoryList, createCategory, deleteCategory, updateCategory } from '#lib/categories.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const categories = $derived(await categoryList());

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

{#snippet row(category: CategoryView, child: boolean)}
	<Item.Root variant="outline" size="sm" class={child ? 'ms-8 w-auto' : ''}>
		<Item.Media variant="icon"><Icon icon={category.icon} class="size-5" /></Item.Media>
		<Item.Content><Item.Title>{category.name}</Item.Title></Item.Content>
		<Item.Actions>
			{#if !child}
				<Button
					variant="ghost"
					size="icon-sm"
					aria-label={m.category_add_child({ parent: category.name })}
					title={m.category_add_child({ parent: category.name })}
					onclick={() => open({ mode: 'child', parent: category })}
				>
					<IconPlus />
				</Button>
			{/if}
			<Button variant="ghost" size="icon-sm" aria-label={m.edit()} title={m.edit()} onclick={() => open({ mode: 'edit', category })}>
				<IconPencil />
			</Button>
			{#if data.can.control}
				<Button
					variant="ghost"
					size="icon-sm"
					aria-label={m.delete()}
					title={m.delete()}
					onclick={() => {
						deleting = category;
						deleteOpen = true;
					}}
				>
					<IconTrash />
				</Button>
			{/if}
		</Item.Actions>
	</Item.Root>
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex items-center justify-between gap-4">
			<h1 class="text-2xl font-semibold">{m.nav_categories()}</h1>
			<Button size="sm" onclick={() => open({ mode: 'top', kind: tab })}>
				<IconPlus data-icon="inline-start" />{m.category_add()}
			</Button>
		</div>
		<Tabs.Root bind:value={tab} class="gap-4">
			<Tabs.List class="w-full">
				<Tabs.Trigger value="expense">{m.kind_expense()}</Tabs.Trigger>
				<Tabs.Trigger value="income">{m.kind_income()}</Tabs.Trigger>
			</Tabs.List>
			{#each ['expense', 'income'] as const as kind (kind)}
				<Tabs.Content value={kind}>
					{#if tops(kind).length === 0}
						<Empty.Root class="border border-dashed">
							<Empty.Header>
								<Empty.Media variant="icon"><IconCategory /></Empty.Media>
								<Empty.Title>{m.category_none()}</Empty.Title>
							</Empty.Header>
						</Empty.Root>
					{:else}
						<Item.Group class="gap-2">
							{#each tops(kind) as parent (parent.id)}
								{@render row(parent, false)}
								{#each children(parent) as child (child.id)}
									{@render row(child, true)}
								{/each}
							{/each}
						</Item.Group>
					{/if}
				</Tabs.Content>
			{/each}
		</Tabs.Root>
	</div>
</div>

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
			<Field.Field>
				<Field.FieldLabel for="category-name">{m.category_name()}</Field.FieldLabel>
				<Input
					id="category-name"
					{...fields.name.as('text', editing.mode === 'edit' ? editing.category.name : '')}
					required
					maxlength={64}
					autocomplete="off"
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel>{m.category_icon()}</Field.FieldLabel>
				<IconPicker
					name={fields.icon.as('text').name}
					value={editing.mode === 'edit' ? editing.category.icon : 'tabler:dots'}
				/>
			</Field.Field>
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
