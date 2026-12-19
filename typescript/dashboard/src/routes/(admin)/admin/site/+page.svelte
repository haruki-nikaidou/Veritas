<script lang="ts">
	import { can } from '#lib/abilities.js';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { siteSettings, updateSiteSettings } from '#lib/site.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const settings = $derived(await siteSettings());
	const mayWrite = $derived(can(data.abilities, 'membership.site.write'));
	const { fields } = updateSiteSettings;

	toastForm(
		() => updateSiteSettings,
		() => m.site_saved()
	);
</script>

<div class="flex flex-col gap-6">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{m.admin_site()}</h1>
		<p class="text-muted-foreground">{m.site_description()}</p>
	</div>

	<form {...updateSiteSettings.enhance(keepValues)}>
		<Field.FieldGroup>
			<Field.Field>
				<Field.FieldLabel for="site-name">{m.site_name()}</Field.FieldLabel>
				<Input id="site-name" {...fields.site_name.as('text', settings.siteName)} required disabled={!mayWrite} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="site-description">{m.site_site_description()}</Field.FieldLabel>
				<Textarea
					id="site-description"
					{...fields.site_description.as('text', settings.siteDescription)}
					disabled={!mayWrite}
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="register-mode">{m.site_register_mode()}</Field.FieldLabel>
				<FormSelect
					id="register-mode"
					name={fields.register_mode.as('text').name}
					value={settings.registerMode ?? 'only_invited'}
					disabled={!mayWrite}
					items={[
						{ value: 'public_available', label: m.site_register_public_available() },
						{ value: 'only_invited', label: m.site_register_only_invited() },
						{ value: 'close', label: m.site_register_close() }
					]}
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="default-locale">{m.site_default_locale()}</Field.FieldLabel>
				<Input
					id="default-locale"
					{...fields.default_locale.as('text', settings.defaultLocale)}
					required
					autocapitalize="none"
					spellcheck="false"
					disabled={!mayWrite}
				/>
				<Field.FieldDescription>{m.site_default_locale_hint()}</Field.FieldDescription>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="web-origin">{m.site_web_origin()}</Field.FieldLabel>
				<Input
					id="web-origin"
					{...fields.web_origin.as('url', settings.webOrigin)}
					required
					disabled={!mayWrite}
				/>
				<Field.FieldDescription>{m.site_web_origin_hint()}</Field.FieldDescription>
			</Field.Field>
			{#if mayWrite}
				<Field.Field orientation="horizontal">
					<Checkbox id="confirm-origin" name={fields.confirm_origin.as('checkbox').name} />
					<Field.FieldContent>
						<Field.FieldLabel for="confirm-origin">{m.site_confirm_origin()}</Field.FieldLabel>
						<Field.FieldDescription>{m.site_confirm_origin_hint()}</Field.FieldDescription>
					</Field.FieldContent>
				</Field.Field>
				<Button type="submit" class="self-start">{m.save()}</Button>
			{/if}
		</Field.FieldGroup>
	</form>
</div>
