<script lang="ts" module>
	/** The dialogs of the changes to qBittorrent that ask for something first. */
	export type ManageDialog =
		| 'delete'
		| 'rename'
		| 'move'
		| 'limits'
		| 'tags'
		| 'qb_category'
		| 'create_qb_category'
		| 'remove_qb_category';
</script>

<script lang="ts">
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import DeleteDialog from '#lib/components/delete-dialog.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { manageTorrents } from '#lib/torrents.remote.js';
	import type { QbCategoryView, TorrentView } from '#lib/torrents.js';

	/**
	 * Every dialog of `manageTorrents`, each its own instance of it; `kind`
	 * names the open one. Those about torrents act on `torrents`, the ones
	 * chosen when the dialog opened; `removing` is the qBittorrent category
	 * `remove_qb_category` asks about.
	 */
	let {
		kind = $bindable(),
		torrents,
		removing,
		qbCategories,
		qbTags
	}: {
		kind: ManageDialog | null;
		torrents: TorrentView[];
		removing: string;
		qbCategories: QbCategoryView[];
		qbTags: string[];
	} = $props();

	const rename = manageTorrents.for('rename');
	const move = manageTorrents.for('move');
	const limits = manageTorrents.for('limits');
	const tags = manageTorrents.for('tags');
	const qbCategory = manageTorrents.for('qb_category');
	const createQbCategory = manageTorrents.for('create_qb_category');
	const removeQbCategory = manageTorrents.for('remove_qb_category');

	type Form = typeof rename;

	const first = $derived(torrents.at(0));
	/** What every chosen torrent has in common; the dialog's field starts empty otherwise. */
	const common = $derived({
		savePath: torrents.every((torrent) => torrent.savePath === first?.savePath) ? (first?.savePath ?? '') : '',
		category: torrents.every((torrent) => torrent.category === first?.category) ? (first?.category ?? '') : ''
	});

	function close(open: boolean) {
		if (!open) kind = null;
	}

	/** A limit in bytes/s as the KiB/s a field shows; empty when there is none. */
	function kib(limit: number | undefined): string {
		return limit !== undefined && limit > 0 ? String(Math.round(limit / 1024)) : '';
	}
</script>

<!-- The torrents a dialog acts on, and the change it asks for, unless it has a field for that. -->
{#snippet hidden(form: Form, action?: string)}
	{#if action !== undefined}
		<input {...form.fields.action.as('hidden', action)} />
	{/if}
	{#each torrents as torrent, index (torrent.infoHash)}
		<input {...form.fields.hashes[index].as('hidden', torrent.infoHash)} />
	{/each}
{/snippet}

<DeleteDialog bind:open={() => kind === 'delete', close} {torrents} />

<FormDialog
	bind:open={() => kind === 'rename', close}
	form={rename}
	title={m.action_rename()}
	description={m.rename_description()}
	submit={m.action_rename()}
>
	{@render hidden(rename, 'rename')}
	<Field.Field>
		<Field.FieldLabel for="rename-name">{m.rename_name()}</Field.FieldLabel>
		<Input id="rename-name" {...rename.fields.value.as('text', first?.name ?? '')} required autocomplete="off" />
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'move', close}
	form={move}
	title={m.action_move()}
	description={m.move_description({ count: torrents.length })}
	submit={m.action_move()}
>
	{@render hidden(move, 'set_location')}
	<Field.Field>
		<Field.FieldLabel for="move-path">{m.move_path()}</Field.FieldLabel>
		<Input id="move-path" {...move.fields.value.as('text', common.savePath)} required autocomplete="off" />
		<Field.FieldDescription>{m.move_path_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'limits', close}
	form={limits}
	title={m.action_limits()}
	description={m.limits_description({ count: torrents.length })}
	submit={m.save()}
>
	{@render hidden(limits, 'set_limits')}
	<Field.Field>
		<Field.FieldLabel for="limits-download">{m.limits_download()}</Field.FieldLabel>
		<Input
			id="limits-download"
			{...limits.fields.download_limit.as('text', torrents.length === 1 ? kib(first?.downloadLimit) : '')}
			type="number"
			min="0"
			step="1"
		/>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="limits-upload">{m.limits_upload()}</Field.FieldLabel>
		<Input
			id="limits-upload"
			{...limits.fields.upload_limit.as('text', torrents.length === 1 ? kib(first?.uploadLimit) : '')}
			type="number"
			min="0"
			step="1"
		/>
		<Field.FieldDescription>{m.limits_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'tags', close}
	form={tags}
	title={m.action_tags()}
	description={m.tags_description({ count: torrents.length })}
	submit={m.save()}
>
	{@render hidden(tags)}
	<Field.Field>
		<Field.FieldLabel for="tags-mode">{m.tags_mode()}</Field.FieldLabel>
		<FormSelect
			id="tags-mode"
			name={tags.fields.action.as('text').name}
			value="add_tags"
			class="w-full"
			items={[
				{ value: 'add_tags', label: m.tags_add() },
				{ value: 'remove_tags', label: m.tags_remove() }
			]}
		/>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="tags-value">{m.tags()}</Field.FieldLabel>
		<Input id="tags-value" {...tags.fields.value.as('text', '')} required autocomplete="off" />
		<Field.FieldDescription>
			{qbTags.length > 0 ? m.tags_hint_existing({ tags: qbTags.join(', ') }) : m.tags_hint()}
		</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'qb_category', close}
	form={qbCategory}
	title={m.action_qb_category()}
	description={m.qb_category_description({ count: torrents.length })}
	submit={m.save()}
>
	{@render hidden(qbCategory, 'set_category')}
	<Field.Field>
		<Field.FieldLabel for="qb-category">{m.qb_category()}</Field.FieldLabel>
		<FormSelect
			id="qb-category"
			name={qbCategory.fields.value.as('text').name}
			value={common.category}
			class="w-full"
			items={[
				{ value: '', label: m.qb_category_none() },
				...qbCategories.map(({ name }) => ({ value: name, label: name }))
			]}
		/>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'create_qb_category', close}
	form={createQbCategory}
	title={m.qb_category_create()}
	description={m.qb_category_create_description()}
	submit={m.create()}
>
	<input {...createQbCategory.fields.action.as('hidden', 'create_category')} />
	<Field.Field>
		<Field.FieldLabel for="qb-category-name">{m.qb_category_name()}</Field.FieldLabel>
		<Input id="qb-category-name" {...createQbCategory.fields.name.as('text', '')} required autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="qb-category-path">{m.add_save_path()}</Field.FieldLabel>
		<Input id="qb-category-path" {...createQbCategory.fields.save_path.as('text', '')} autocomplete="off" />
		<Field.FieldDescription>{m.add_save_path_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<ConfirmForm
	bind:open={() => kind === 'remove_qb_category', close}
	form={removeQbCategory}
	title={m.qb_category_remove_title({ name: removing })}
	description={m.qb_category_remove_description()}
	confirm={m.remove()}
>
	<input {...removeQbCategory.fields.action.as('hidden', 'remove_category')} />
	<input {...removeQbCategory.fields.value.as('hidden', removing)} />
</ConfirmForm>
