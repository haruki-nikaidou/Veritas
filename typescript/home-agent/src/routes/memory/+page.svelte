<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { BrainIcon, PinIcon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import * as Table from 'ui-shadcn/table';
	import * as Tabs from 'ui-shadcn/tabs';
	import { Textarea } from 'ui-shadcn/textarea';
	import { MEMORY_KINDS, memoryKindDescription, memoryKindLabel, type MemoryKindName } from '#lib/memory.js';
	import { deleteMemory, memoryList, saveMemory } from '#lib/memory.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const records = $derived(await memoryList());

	type MemoryRecord = (typeof records)[number];

	let tab = $state<'all' | MemoryKindName>('all');
	const shown = $derived(tab === 'all' ? records : records.filter((record) => record.kind === tab));

	/** The record the dialog edits; `null`: it adds one. */
	let editing = $state<MemoryRecord | null>(null);
	let editOpen = $state(false);
	let kind = $state<MemoryKindName>('fact');

	function open(record: MemoryRecord | null) {
		editing = record;
		kind = record?.kind ?? (tab === 'all' ? 'fact' : tab);
		editOpen = true;
	}

	const kindItems = MEMORY_KINDS.map((value) => ({ value, label: memoryKindLabel(value) }));
</script>

<PageTitle parts={[m.nav_memory()]} />

<PageHeader>
	<h1 class="truncate text-sm font-medium">{m.nav_memory()}</h1>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h2 class="text-xl font-semibold">{m.nav_memory()}</h2>
				<p class="text-muted">{m.memory_page_description()}</p>
			</div>
			<div class="ms-auto">
				<Button onclick={() => open(null)}>{m.memory_add()}</Button>
			</div>
		</div>

		<Tabs.Root bind:value={() => tab, (next) => (tab = next as typeof tab)}>
			<Tabs.List class="max-w-full overflow-x-auto">
				<Tabs.Trigger value="all">{m.memory_kind_all()}</Tabs.Trigger>
				{#each MEMORY_KINDS as value (value)}
					<Tabs.Trigger {value}>{memoryKindLabel(value)}</Tabs.Trigger>
				{/each}
			</Tabs.List>
		</Tabs.Root>

		{#if tab !== 'all'}
			<p class="text-sm text-muted">{memoryKindDescription(tab)}</p>
		{/if}

		{#if shown.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={BrainIcon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.memory_none()}</Empty.Title>
					<Empty.Description>{m.memory_none_description()}</Empty.Description>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>{m.memory_key()}</Table.Head>
						<Table.Head>{m.memory_content()}</Table.Head>
						<Table.Head>{m.memory_kind()}</Table.Head>
						<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each shown as record (record.id)}
						<Table.Row>
							<Table.Cell class="max-w-48 align-top">
								<div class="flex items-center gap-1.5">
									{#if record.pinned}
										<HugeiconsIcon icon={PinIcon} strokeWidth={2} class="size-4 shrink-0 text-muted" aria-label={m.memory_pinned()} />
									{/if}
									<span class="truncate font-medium">{record.key}</span>
								</div>
							</Table.Cell>
							<Table.Cell class="max-w-md align-top whitespace-normal">
								<p class="line-clamp-3">{record.content}</p>
							</Table.Cell>
							<Table.Cell class="align-top">
								<Badge variant="outline">{memoryKindLabel(record.kind)}</Badge>
							</Table.Cell>
							<Table.Cell class="align-top">
								<div class="flex justify-end gap-2">
									<Button variant="outline" size="sm" onclick={() => open(record)}>{m.edit()}</Button>
									<ConfirmForm
										form={deleteMemory.for(record.id)}
										label={m.delete()}
										title={m.memory_delete_title({ key: record.key })}
										description={m.memory_delete_description()}
										confirm={m.delete()}
										success={() => m.memory_deleted()}
									/>
								</div>
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		{/if}
	</div>
</div>

<!-- One dialog for adding and editing: a record is replaced by its kind and key, so editing keeps both. -->
<FormDialog
	form={saveMemory}
	title={editing === null ? m.memory_add() : m.memory_edit()}
	submit={m.save()}
	success={() => m.memory_saved()}
	bind:open={editOpen}
>
	<Field.Field>
		<Field.FieldLabel for="memory-kind">{m.memory_kind()}</Field.FieldLabel>
		<FormSelect
			id="memory-kind"
			name={saveMemory.fields.kind.as('text').name}
			items={kindItems}
			bind:value={kind}
			disabled={editing !== null}
			class="w-full"
		/>
		{#if editing !== null}
			<!-- A disabled select posts nothing. -->
			<input type="hidden" name={saveMemory.fields.kind.as('text').name} value={kind} />
		{/if}
		<Field.FieldDescription>{memoryKindDescription(kind)}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="memory-key">{m.memory_key()}</Field.FieldLabel>
		<Input
			id="memory-key"
			{...saveMemory.fields.key.as('text', editing?.key ?? '')}
			readonly={editing !== null}
			maxlength={120}
			required
			autocomplete="off"
		/>
		<Field.FieldDescription>{m.memory_key_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="memory-content">{m.memory_content()}</Field.FieldLabel>
		<Textarea
			id="memory-content"
			{...saveMemory.fields.content.as('text', editing?.content ?? '')}
			maxlength={2000}
			rows={4}
			required
		/>
	</Field.Field>
	<SwitchField
		id="memory-pinned"
		name={saveMemory.fields.pinned.as('checkbox').name}
		label={m.memory_pinned()}
		description={m.memory_pinned_hint()}
		checked={editing?.pinned ?? false}
	/>
</FormDialog>
