<script lang="ts">
	import AttributeFields from '#lib/components/attribute-fields.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { saveMetadata } from '#lib/torrents.remote.js';
	import type { CategoryView, TorrentView } from '#lib/torrents.js';

	/**
	 * Edits what Veritas keeps about `torrent`: its title, its category and
	 * its attributes. Open to every member who sees the torrent.
	 */
	let {
		open = $bindable(false),
		torrent,
		categories
	}: { open: boolean; torrent: TorrentView | undefined; categories: CategoryView[] } = $props();

	const { fields } = saveMetadata;
</script>

<FormDialog
	bind:open
	form={saveMetadata}
	title={m.metadata_title()}
	description={torrent?.name}
	submit={m.save()}
	success={() => m.toast_metadata_saved()}
>
	<input {...fields.hash.as('hidden', torrent?.infoHash ?? '')} />
	<Field.Field>
		<Field.FieldLabel for="metadata-title">{m.metadata_title_field()}</Field.FieldLabel>
		<Input
			id="metadata-title"
			{...fields.title.as('text', torrent?.title ?? '')}
			maxlength={512}
			autocomplete="off"
		/>
		<Field.FieldDescription>{m.metadata_title_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="metadata-category">{m.metadata_category()}</Field.FieldLabel>
		<FormSelect
			id="metadata-category"
			name={fields.category_id.as('text').name}
			value={torrent?.categoryId ?? ''}
			class="w-full"
			items={[
				{ value: '', label: m.filter_uncategorized() },
				...categories.map(({ id, name }) => ({ value: id, label: name }))
			]}
		/>
	</Field.Field>
	<AttributeFields field={fields.attributes} attributes={torrent?.attributes ?? {}} />
</FormDialog>
