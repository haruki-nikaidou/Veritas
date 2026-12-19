<script lang="ts">
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { setStorageBackend, storageBackend } from '#lib/storage.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const backend = $derived(await storageBackend());
	const { fields } = setStorageBackend;

	toastForm(() => setStorageBackend, () => m.storage_connection_saved());
</script>

<div class="flex flex-col gap-8">
	<div class="flex flex-col gap-1">
		<div class="flex flex-wrap items-center gap-3">
			<h2 class="text-xl font-semibold">{m.storage_nav_connection()}</h2>
			{#if backend.configured}
				<Badge variant="secondary">{m.storage_connection_on()}</Badge>
			{:else}
				<Badge variant="outline">{m.storage_connection_off()}</Badge>
			{/if}
		</div>
		<p class="text-muted-foreground">{m.storage_connection_page_description()}</p>
	</div>

	<form {...setStorageBackend.enhance(keepValues)}>
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="storage-endpoint">{m.storage_connection_endpoint()}</Field.FieldLabel>
				<Input id="storage-endpoint" {...fields.endpoint.as('url', backend.endpoint)} placeholder="https://" required />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-region">{m.storage_connection_region()}</Field.FieldLabel>
				<Input
					id="storage-region"
					{...fields.region.as('text', backend.configured ? backend.region : 'us-east-1')}
					autocapitalize="none"
					spellcheck="false"
					required
				/>
				<Field.FieldDescription>{m.storage_connection_region_hint()}</Field.FieldDescription>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-bucket">{m.storage_connection_bucket()}</Field.FieldLabel>
				<Input
					id="storage-bucket"
					{...fields.bucket.as('text', backend.bucket)}
					autocapitalize="none"
					spellcheck="false"
					required
				/>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Switch
					id="storage-path-style"
					name={fields.path_style.as('checkbox').name}
					checked={backend.configured ? backend.pathStyle : true}
				/>
				<Field.FieldContent>
					<Field.FieldLabel for="storage-path-style">{m.storage_connection_path_style()}</Field.FieldLabel>
					<Field.FieldDescription>{m.storage_connection_path_style_hint()}</Field.FieldDescription>
				</Field.FieldContent>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-access-key">{m.storage_connection_access_key()}</Field.FieldLabel>
				<Input
					id="storage-access-key"
					{...fields.access_key_id.as('text', backend.accessKeyId)}
					autocomplete="off"
					autocapitalize="none"
					spellcheck="false"
					required
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-secret-key">{m.storage_connection_secret_key()}</Field.FieldLabel>
				<Input
					id="storage-secret-key"
					{...fields._secret_access_key.as('password')}
					autocomplete="off"
					required={!backend.configured}
				/>
				{#if backend.configured}
					<Field.FieldDescription>{m.storage_connection_secret_key_keep()}</Field.FieldDescription>
				{/if}
			</Field.Field>
			<p class="text-sm text-muted-foreground">{m.storage_connection_hint()}</p>
			<Button type="submit" class="self-start">{m.save()}</Button>
		</Field.FieldGroup>
	</form>
</div>
