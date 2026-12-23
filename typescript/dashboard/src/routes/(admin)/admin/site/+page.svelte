<script lang="ts">
	import { Button, Checkbox, Heading, Stack, TextArea, TextInput } from 'carbon-components-svelte';
	import { can } from '#lib/abilities.js';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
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

<PageTitle parts={[m.admin_site(), m.nav_admin()]} />

<Stack gap={7}>
	<Stack gap={3}>
		<Heading type="heading-04">{m.admin_site()}</Heading>
		<p class="secondary">{m.site_description()}</p>
	</Stack>

	<form {...updateSiteSettings.enhance(keepValues)}>
		<Stack gap={6}>
			<TextInput
				id="site-name"
				labelText={m.site_name()}
				{...fields.site_name.as('text', settings.siteName)}
				required
				disabled={!mayWrite}
			/>
			<TextArea
				id="site-description"
				labelText={m.site_site_description()}
				{...fields.site_description.as('text', settings.siteDescription)}
				disabled={!mayWrite}
			/>
			<FormSelect
				id="register-mode"
				name={fields.register_mode.as('text').name}
				labelText={m.site_register_mode()}
				value={settings.registerMode ?? 'only_invited'}
				disabled={!mayWrite}
				items={[
					{ value: 'public_available', label: m.site_register_public_available() },
					{ value: 'only_invited', label: m.site_register_only_invited() },
					{ value: 'close', label: m.site_register_close() }
				]}
			/>
			<TextInput
				id="default-locale"
				labelText={m.site_default_locale()}
				helperText={m.site_default_locale_hint()}
				{...fields.default_locale.as('text', settings.defaultLocale)}
				required
				autocapitalize="none"
				spellcheck="false"
				disabled={!mayWrite}
			/>
			<TextInput
				id="web-origin"
				labelText={m.site_web_origin()}
				helperText={m.site_web_origin_hint()}
				{...fields.web_origin.as('url', settings.webOrigin)}
				required
				disabled={!mayWrite}
			/>
			{#if mayWrite}
				<Checkbox
					id="confirm-origin"
					name={fields.confirm_origin.as('checkbox').name}
					labelText={m.site_confirm_origin()}
					helperText={m.site_confirm_origin_hint()}
				/>
				<div><Button type="submit">{m.save()}</Button></div>
			{/if}
		</Stack>
	</form>
</Stack>

<style>
	.secondary {
		color: var(--cds-text-secondary);
	}
</style>
