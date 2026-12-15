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
	import type { QbCategoryView, TorrentView } from '#lib/torrents.js';

	/**
	 * Every dialog of the `manage` action; `kind` names the open one. Those
	 * about torrents act on `torrents`, the ones chosen when the dialog
	 * opened; `removing` is the qBittorrent category `remove_qb_category`
	 * asks about.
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

{#snippet hashes()}
	{#each torrents as torrent (torrent.infoHash)}
		<input type="hidden" name="hash" value={torrent.infoHash} />
	{/each}
{/snippet}

<DeleteDialog bind:open={() => kind === 'delete', close} {torrents} />

<FormDialog
	bind:open={() => kind === 'rename', close}
	action="?/manage"
	title={m.action_rename()}
	description={m.rename_description()}
	submit={m.action_rename()}
	fields={{ action: 'rename' }}
>
	{@render hashes()}
	<Field.Field>
		<Field.FieldLabel for="rename-name">{m.rename_name()}</Field.FieldLabel>
		<Input id="rename-name" name="value" value={first?.name ?? ''} required autocomplete="off" />
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'move', close}
	action="?/manage"
	title={m.action_move()}
	description={m.move_description({ count: torrents.length })}
	submit={m.action_move()}
	fields={{ action: 'set_location' }}
>
	{@render hashes()}
	<Field.Field>
		<Field.FieldLabel for="move-path">{m.move_path()}</Field.FieldLabel>
		<Input id="move-path" name="value" value={common.savePath} required autocomplete="off" />
		<Field.FieldDescription>{m.move_path_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'limits', close}
	action="?/manage"
	title={m.action_limits()}
	description={m.limits_description({ count: torrents.length })}
	submit={m.save()}
	fields={{ action: 'set_limits' }}
>
	{@render hashes()}
	<Field.Field>
		<Field.FieldLabel for="limits-download">{m.limits_download()}</Field.FieldLabel>
		<Input
			id="limits-download"
			name="download_limit"
			type="number"
			min="0"
			step="1"
			value={torrents.length === 1 ? kib(first?.downloadLimit) : ''}
		/>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="limits-upload">{m.limits_upload()}</Field.FieldLabel>
		<Input
			id="limits-upload"
			name="upload_limit"
			type="number"
			min="0"
			step="1"
			value={torrents.length === 1 ? kib(first?.uploadLimit) : ''}
		/>
		<Field.FieldDescription>{m.limits_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'tags', close}
	action="?/manage"
	title={m.action_tags()}
	description={m.tags_description({ count: torrents.length })}
	submit={m.save()}
>
	{@render hashes()}
	<Field.Field>
		<Field.FieldLabel for="tags-mode">{m.tags_mode()}</Field.FieldLabel>
		<FormSelect
			id="tags-mode"
			name="action"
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
		<Input id="tags-value" name="value" required autocomplete="off" />
		<Field.FieldDescription>
			{qbTags.length > 0 ? m.tags_hint_existing({ tags: qbTags.join(', ') }) : m.tags_hint()}
		</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<FormDialog
	bind:open={() => kind === 'qb_category', close}
	action="?/manage"
	title={m.action_qb_category()}
	description={m.qb_category_description({ count: torrents.length })}
	submit={m.save()}
	fields={{ action: 'set_category' }}
>
	{@render hashes()}
	<Field.Field>
		<Field.FieldLabel for="qb-category">{m.qb_category()}</Field.FieldLabel>
		<FormSelect
			id="qb-category"
			name="value"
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
	action="?/manage"
	title={m.qb_category_create()}
	description={m.qb_category_create_description()}
	submit={m.create()}
	fields={{ action: 'create_category' }}
>
	<Field.Field>
		<Field.FieldLabel for="qb-category-name">{m.qb_category_name()}</Field.FieldLabel>
		<Input id="qb-category-name" name="name" required autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="qb-category-path">{m.add_save_path()}</Field.FieldLabel>
		<Input id="qb-category-path" name="save_path" autocomplete="off" />
		<Field.FieldDescription>{m.add_save_path_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>

<ConfirmForm
	bind:open={() => kind === 'remove_qb_category', close}
	action="?/manage"
	title={m.qb_category_remove_title({ name: removing })}
	description={m.qb_category_remove_description()}
	confirm={m.remove()}
	fields={{ action: 'remove_category', value: removing }}
/>
