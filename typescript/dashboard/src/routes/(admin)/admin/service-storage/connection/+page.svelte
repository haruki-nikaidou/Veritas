<script lang="ts">
	import { enhance } from '$app/forms';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		(result) => {
			switch (result.done) {
				case 'connection':
					return m.storage_connection_saved();
			}
		}
	);
</script>

<div class="flex flex-col gap-8">
	<div class="flex flex-col gap-1">
		<div class="flex flex-wrap items-center gap-3">
			<h2 class="text-xl font-semibold">{m.storage_nav_connection()}</h2>
			{#if data.backend.configured}
				<Badge variant="secondary">{m.storage_connection_on()}</Badge>
			{:else}
				<Badge variant="outline">{m.storage_connection_off()}</Badge>
			{/if}
		</div>
		<p class="text-muted-foreground">{m.storage_connection_page_description()}</p>
	</div>

	<form
		method="POST"
		action={formAction('connection')}
		use:enhance={() =>
			({ update }) =>
				update({ reset: false })}
	>
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="storage-endpoint">{m.storage_connection_endpoint()}</Field.FieldLabel>
				<Input
					id="storage-endpoint"
					name="endpoint"
					type="url"
					placeholder="https://"
					value={data.backend.endpoint}
					required
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-region">{m.storage_connection_region()}</Field.FieldLabel>
				<Input
					id="storage-region"
					name="region"
					autocapitalize="none"
					spellcheck="false"
					value={data.backend.configured ? data.backend.region : 'us-east-1'}
					required
				/>
				<Field.FieldDescription>{m.storage_connection_region_hint()}</Field.FieldDescription>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-bucket">{m.storage_connection_bucket()}</Field.FieldLabel>
				<Input
					id="storage-bucket"
					name="bucket"
					autocapitalize="none"
					spellcheck="false"
					value={data.backend.bucket}
					required
				/>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Switch
					id="storage-path-style"
					name="path_style"
					checked={data.backend.configured ? data.backend.pathStyle : true}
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
					name="access_key_id"
					autocomplete="off"
					autocapitalize="none"
					spellcheck="false"
					value={data.backend.accessKeyId}
					required
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="storage-secret-key">{m.storage_connection_secret_key()}</Field.FieldLabel>
				<Input
					id="storage-secret-key"
					name="secret_access_key"
					type="password"
					autocomplete="off"
					required={!data.backend.configured}
				/>
				{#if data.backend.configured}
					<Field.FieldDescription>{m.storage_connection_secret_key_keep()}</Field.FieldDescription>
				{/if}
			</Field.Field>
			<p class="text-sm text-muted-foreground">{m.storage_connection_hint()}</p>
			<Button type="submit" class="self-start">{m.save()}</Button>
		</Field.FieldGroup>
	</form>
</div>
