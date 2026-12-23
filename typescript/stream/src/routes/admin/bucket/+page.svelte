<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { Switch } from 'ui-shadcn/switch';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { bucket as bucketQuery, setBucket } from '#lib/bucket.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const bucket = $derived(await bucketQuery());
	const { fields } = setBucket;

	toastForm(() => setBucket, () => m.bucket_saved(), { failures: false });
</script>

<PageTitle parts={[m.bucket_title(), m.nav_admin()]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-1">
			<div class="flex flex-wrap items-center gap-3">
				<h1 class="text-2xl font-semibold">{m.bucket_title()}</h1>
				{#if bucket.configured}
					<Badge variant="secondary">{m.bucket_on()}</Badge>
				{:else}
					<Badge variant="outline">{m.bucket_off()}</Badge>
				{/if}
			</div>
			<p class="text-muted">{m.bucket_description()}</p>
		</div>

		<form {...setBucket.enhance(keepValues)}>
			<Field.FieldGroup>
				<FormAlert issues={fields.allIssues()} />
				<Field.Field>
					<Field.FieldLabel for="bucket-endpoint">{m.bucket_endpoint()}</Field.FieldLabel>
					<Input id="bucket-endpoint" {...fields.endpoint.as('url', bucket.endpoint)} placeholder="https://" required />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="bucket-region">{m.bucket_region()}</Field.FieldLabel>
					<Input
						id="bucket-region"
						{...fields.region.as('text', bucket.configured ? bucket.region : 'us-east-1')}
						autocapitalize="none"
						spellcheck="false"
						required
					/>
					<Field.FieldDescription>{m.bucket_region_hint()}</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="bucket-name">{m.bucket_name()}</Field.FieldLabel>
					<Input
						id="bucket-name"
						{...fields.bucket.as('text', bucket.bucket)}
						autocapitalize="none"
						spellcheck="false"
						required
					/>
				</Field.Field>
				<Field.Field orientation="horizontal">
					<Switch
						id="bucket-path-style"
						name={fields.path_style.as('checkbox').name}
						checked={bucket.configured ? bucket.pathStyle : true}
					/>
					<Field.FieldContent>
						<Field.FieldLabel for="bucket-path-style">{m.bucket_path_style()}</Field.FieldLabel>
						<Field.FieldDescription>{m.bucket_path_style_hint()}</Field.FieldDescription>
					</Field.FieldContent>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="bucket-access-key">{m.bucket_access_key()}</Field.FieldLabel>
					<Input
						id="bucket-access-key"
						{...fields.access_key_id.as('text', bucket.accessKeyId)}
						autocomplete="off"
						autocapitalize="none"
						spellcheck="false"
						required
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="bucket-secret-key">{m.bucket_secret_key()}</Field.FieldLabel>
					<Input
						id="bucket-secret-key"
						{...fields._secret_access_key.as('password')}
						autocomplete="off"
						required={!bucket.configured}
					/>
					{#if bucket.configured}
						<Field.FieldDescription>{m.bucket_secret_key_keep()}</Field.FieldDescription>
					{/if}
				</Field.Field>
				<p class="text-sm text-muted">{m.bucket_hint()}</p>
				<Button type="submit" class="self-start" disabled={setBucket.pending > 0}>{m.save()}</Button>
			</Field.FieldGroup>
		</form>
	</div>
</div>
