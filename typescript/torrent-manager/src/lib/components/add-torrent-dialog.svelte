<script lang="ts">
	import { enhance } from '$app/forms';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { formAction } from '#lib/form-action.js';
	import type { FormError } from '#lib/form-error.js';
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_TORRENT_FILE_BYTES, type Can, type QbCategoryView } from '#lib/torrents.js';

	/**
	 * Adds a torrent, from a link or a .torrent file. A member who may only
	 * add from the known sources (`hosts`) gets the link alone, with the hosts
	 * it may point at; TorrentService decides what is accepted.
	 */
	let {
		open = $bindable(false),
		can,
		hosts,
		qbCategories,
		qbTags
	}: {
		open: boolean;
		can: Can;
		hosts: string[];
		qbCategories: QbCategoryView[];
		qbTags: string[];
	} = $props();

	let tab = $state('link');
	let failure = $state<Record<string, unknown> | null>(null);

	const OPTIONS = [
		{ name: 'stopped', label: m.add_stopped },
		{ name: 'skip_checking', label: m.add_skip_checking },
		{ name: 'sequential', label: m.add_sequential }
	];
</script>

{#snippet link()}
	<Field.Field>
		<Field.FieldLabel for="add-url">{m.add_url()}</Field.FieldLabel>
		<Input id="add-url" name="url" required autocomplete="off" />
		<Field.FieldDescription>
			{#if can.addArbitrary}
				{m.add_url_hint_any()}
			{:else if hosts.length > 0}
				{m.add_url_hint_known({ hosts: hosts.join(', ') })}
			{:else}
				{m.add_url_hint_none()}
			{/if}
		</Field.FieldDescription>
	</Field.Field>
{/snippet}

<Dialog.Root
	bind:open
	onOpenChange={() => {
		failure = null;
		tab = 'link';
	}}
>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-lg">
		<form
			method="POST"
			action={formAction('add')}
			enctype="multipart/form-data"
			class="flex flex-col gap-6"
			use:enhance={({ formData, cancel }) => {
				// The action refuses it too; this spares the upload.
				const file = formData.get('file');
				if (file instanceof File && file.size > MAX_TORRENT_FILE_BYTES) {
					failure = { error: 'invalid', detail: m.add_file_too_large() } satisfies FormError;
					cancel();
				}
				return async ({ result, update }) => {
					if (result.type === 'failure') {
						failure = result.data ?? null;
						return;
					}
					open = false;
					await update();
				};
			}}
		>
			<Dialog.Header>
				<Dialog.Title>{m.add_title()}</Dialog.Title>
				<Dialog.Description>{m.add_description()}</Dialog.Description>
			</Dialog.Header>
			<FormAlert form={failure} />
			<Field.FieldGroup>
				{#if can.addArbitrary}
					<Tabs.Root bind:value={tab}>
						<Tabs.List>
							<Tabs.Trigger value="link">{m.add_tab_link()}</Tabs.Trigger>
							<Tabs.Trigger value="file">{m.add_tab_file()}</Tabs.Trigger>
						</Tabs.List>
						<!-- Only the tab shown is in the form: the other source is not submitted. -->
						<Tabs.Content value="link">
							{#if tab === 'link'}
								{@render link()}
							{/if}
						</Tabs.Content>
						<Tabs.Content value="file">
							{#if tab === 'file'}
								<Field.Field>
									<Field.FieldLabel for="add-file">{m.add_file()}</Field.FieldLabel>
									<Input
										id="add-file"
										name="file"
										type="file"
										accept=".torrent,application/x-bittorrent"
										required
									/>
									<Field.FieldDescription>{m.add_file_hint()}</Field.FieldDescription>
								</Field.Field>
							{/if}
						</Tabs.Content>
					</Tabs.Root>
				{:else}
					{@render link()}
				{/if}
				<Field.Field>
					<Field.FieldLabel for="add-save-path">{m.add_save_path()}</Field.FieldLabel>
					<Input id="add-save-path" name="save_path" autocomplete="off" />
					<Field.FieldDescription>{m.add_save_path_hint()}</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="add-rename">{m.add_rename()}</Field.FieldLabel>
					<Input id="add-rename" name="rename" autocomplete="off" />
					<Field.FieldDescription>{m.add_rename_hint()}</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="add-category">{m.qb_category()}</Field.FieldLabel>
					<FormSelect
						id="add-category"
						name="category"
						value=""
						class="w-full"
						items={[
							{ value: '', label: m.qb_category_none() },
							...qbCategories.map(({ name }) => ({ value: name, label: name }))
						]}
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="add-tags">{m.tags()}</Field.FieldLabel>
					<Input id="add-tags" name="tags" autocomplete="off" />
					<Field.FieldDescription>
						{qbTags.length > 0 ? m.tags_hint_existing({ tags: qbTags.join(', ') }) : m.tags_hint()}
					</Field.FieldDescription>
				</Field.Field>
				<Field.FieldSet>
					<Field.FieldLegend variant="label">{m.add_options()}</Field.FieldLegend>
					<Field.FieldGroup class="gap-3">
						{#each OPTIONS as option (option.name)}
							<Field.Field orientation="horizontal">
								<Checkbox id="add-{option.name}" name={option.name} />
								<Field.FieldLabel for="add-{option.name}">{option.label()}</Field.FieldLabel>
							</Field.Field>
						{/each}
					</Field.FieldGroup>
				</Field.FieldSet>
			</Field.FieldGroup>
			<Dialog.Footer>
				<Button type="submit">{m.action_add()}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
