<script lang="ts">
	import { Button, PasswordInput, Stack, Tag, Text, TextInput, Toggle } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { setStorageBackend, storageBackend } from '#lib/storage.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const backend = $derived(await storageBackend());
	const { fields } = setStorageBackend;

	toastForm(() => setStorageBackend, () => m.storage_connection_saved());
</script>

<PageTitle parts={[m.storage_nav_connection(), m.admin_service_storage()]} />

<Stack gap={7}>
	<Stack gap={2}>
		<Stack orientation="horizontal" wrap="wrap" align="center" gap={3}>
			<Text tag="h2" type="heading-03">{m.storage_nav_connection()}</Text>
			{#if backend.configured}
				<Tag size="sm" type="green">{m.storage_connection_on()}</Tag>
			{:else}
				<Tag size="sm" type="outline">{m.storage_connection_off()}</Tag>
			{/if}
		</Stack>
		<Text color="secondary">{m.storage_connection_page_description()}</Text>
	</Stack>

	<form {...setStorageBackend.enhance(keepValues)}>
		<Stack gap={6}>
			<TextInput
				id="storage-endpoint"
				{...fields.endpoint.as('url', backend.endpoint)}
				labelText={m.storage_connection_endpoint()}
				placeholder="https://"
				required
			/>
			<TextInput
				id="storage-region"
				{...fields.region.as('text', backend.configured ? backend.region : 'us-east-1')}
				labelText={m.storage_connection_region()}
				helperText={m.storage_connection_region_hint()}
				autocapitalize="none"
				spellcheck="false"
				required
			/>
			<TextInput
				id="storage-bucket"
				{...fields.bucket.as('text', backend.bucket)}
				labelText={m.storage_connection_bucket()}
				autocapitalize="none"
				spellcheck="false"
				required
			/>
			<!-- No on/off text beside the switch: the label and hint say what it does. -->
			<Toggle
				id="storage-path-style"
				name={fields.path_style.as('checkbox').name}
				toggled={backend.configured ? backend.pathStyle : true}
				labelText={m.storage_connection_path_style()}
				helperText={m.storage_connection_path_style_hint()}
				labelA=""
				labelB=""
			/>
			<TextInput
				id="storage-access-key"
				{...fields.access_key_id.as('text', backend.accessKeyId)}
				labelText={m.storage_connection_access_key()}
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
				required
			/>
			<PasswordInput
				id="storage-secret-key"
				{...fields._secret_access_key.as('password')}
				labelText={m.storage_connection_secret_key()}
				helperText={backend.configured ? m.storage_connection_secret_key_keep() : ''}
				showPasswordLabel={m.password_show()}
				hidePasswordLabel={m.password_hide()}
				autocomplete="off"
				required={!backend.configured}
			/>
			<Text type="body-compact-01" color="secondary">{m.storage_connection_hint()}</Text>
			<div>
				<Button type="submit">{m.save()}</Button>
			</div>
		</Stack>
	</form>
</Stack>
