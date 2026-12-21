<script lang="ts">
	import {
		Button,
		Checkbox,
		ComposedModal,
		ContentSwitcher,
		FileUploaderButton,
		FormGroup,
		ModalBody,
		ModalFooter,
		ModalHeader,
		Stack,
		Switch,
		TextInput
	} from 'carbon-components-svelte';
	import { untrack } from 'svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import { addTorrent } from '#lib/torrents.remote.js';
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

	const { fields } = addTorrent;

	/** The source shown: 0 the link, 1 the file. */
	let source = $state(0);
	/** Whether the form was submitted since the dialog opened: only then are its issues this opening's. */
	let tried = $state(false);
	/** Whether the file chosen is larger than TorrentService takes: the form refuses it too, but this spares the upload. */
	let tooLarge = $state(false);
	/** Counts the openings: the modal keeps its content once opened, and each opening mounts the fields anew. */
	let opening = $state(0);

	const OPTIONS = [
		{ name: 'stopped', label: m.add_stopped },
		{ name: 'skip_checking', label: m.add_skip_checking },
		{ name: 'sequential', label: m.add_sequential }
	] as const;

	toastForm(() => addTorrent, () => m.toast_added(), { failures: false });

	// Each opening starts afresh: on the link, with empty fields and no issues.
	$effect.pre(() => {
		if (!open) return;
		untrack(() => {
			addTorrent.fields.set({});
			source = 0;
			tried = false;
			tooLarge = false;
			opening++;
		});
	});

	const urlHint = $derived(
		can.addArbitrary
			? m.add_url_hint_any()
			: hosts.length > 0
				? m.add_url_hint_known({ hosts: hosts.join(', ') })
				: m.add_url_hint_none()
	);
</script>

<ComposedModal bind:open lazy>
	<form
		{...addTorrent.enhance(async ({ element, submit }) => {
			const file = element.querySelector<HTMLInputElement>('input[type="file"]')?.files?.[0];
			tooLarge = file !== undefined && file.size > MAX_TORRENT_FILE_BYTES;
			if (tooLarge) return;
			tried = true;
			if (await submit()) open = false;
		})}
		enctype="multipart/form-data"
	>
		<ModalHeader title={m.add_title()} iconDescription={m.dialog_close()} />
		<ModalBody hasForm>
			{#key opening}
				<Stack gap={6}>
					<p>{m.add_description()}</p>
					<FormAlert
						issues={tooLarge
							? [{ message: m.add_file_too_large(), path: [] }]
							: tried
								? addTorrent.fields.allIssues()
								: undefined}
					/>
					{#if can.addArbitrary}
						<ContentSwitcher bind:selectedIndex={source} size="sm">
							<Switch text={m.add_tab_link()} />
							<Switch text={m.add_tab_file()} />
						</ContentSwitcher>
					{/if}
					<!-- Only the source shown is in the form: the other one is not submitted. -->
					{#if source === 1 && can.addArbitrary}
						<div class="bx--form-item">
							<p class="bx--file--label">{m.add_file()}</p>
							<p id="add-file-hint" class="bx--label-description">{m.add_file_hint()}</p>
							<FileUploaderButton
								id="add-file"
								name={fields.file.as('file').name}
								accept={['.torrent', 'application/x-bittorrent']}
								required
								kind="tertiary"
								labelText={m.add_file()}
								aria-describedby="add-file-hint"
							/>
						</div>
					{:else}
						<TextInput
							id="add-url"
							labelText={m.add_url()}
							helperText={urlHint}
							{...fields.url.as('text', '')}
							required
							autocomplete="off"
						/>
					{/if}
					<TextInput
						id="add-save-path"
						labelText={m.add_save_path()}
						helperText={m.add_save_path_hint()}
						{...fields.save_path.as('text', '')}
						autocomplete="off"
					/>
					<TextInput
						id="add-rename"
						labelText={m.add_rename()}
						helperText={m.add_rename_hint()}
						{...fields.rename.as('text', '')}
						autocomplete="off"
					/>
					<FormSelect
						id="add-category"
						name={fields.category.as('text').name}
						labelText={m.qb_category()}
						value=""
						items={[
							{ value: '', label: m.qb_category_none() },
							...qbCategories.map(({ name }) => ({ value: name, label: name }))
						]}
					/>
					<TextInput
						id="add-tags"
						labelText={m.tags()}
						helperText={qbTags.length > 0 ? m.tags_hint_existing({ tags: qbTags.join(', ') }) : m.tags_hint()}
						{...fields.tags.as('text', '')}
						autocomplete="off"
					/>
					<FormGroup legendText={m.add_options()} noMargin>
						{#each OPTIONS as option (option.name)}
							<Checkbox
								id="add-{option.name}"
								name={fields[option.name].as('checkbox').name}
								labelText={option.label()}
							/>
						{/each}
					</FormGroup>
				</Stack>
			{/key}
		</ModalBody>
		<ModalFooter>
			<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
			<Button type="submit" disabled={addTorrent.pending > 0}>{m.action_add()}</Button>
		</ModalFooter>
	</form>
</ComposedModal>

<style>
	/* The modal lays out its header, body and footer as its own grid rows. */
	form {
		display: contents;
	}
</style>
