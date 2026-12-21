<script lang="ts">
	import { Checkbox } from 'carbon-components-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { manageTorrents } from '#lib/torrents.remote.js';
	import type { TorrentView } from '#lib/torrents.js';

	/** Asks before `torrents` are deleted from qBittorrent, with their files or without. */
	let { open = $bindable(false), torrents }: { open: boolean; torrents: TorrentView[] } = $props();

	const remove = manageTorrents.for('delete');
</script>

<ConfirmForm
	bind:open
	form={remove}
	title={torrents.length === 1
		? m.delete_title_one({ name: torrents[0].title || torrents[0].name })
		: m.delete_title_many({ count: torrents.length })}
	description={m.delete_description()}
	confirm={m.action_delete()}
>
	<input {...remove.fields.action.as('hidden', 'delete')} />
	{#each torrents as torrent, index (torrent.infoHash)}
		<input {...remove.fields.hashes[index].as('hidden', torrent.infoHash)} />
	{/each}
	<Checkbox id="delete-files" name={remove.fields.delete_files.as('checkbox').name} labelText={m.delete_files()} />
</ConfirmForm>
