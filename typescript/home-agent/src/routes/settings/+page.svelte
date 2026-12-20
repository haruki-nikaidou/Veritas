<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageHeader from '#lib/components/page-header.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { saveSearchBackend, searchBackend } from '#lib/settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const backend = $derived(await searchBackend());

	toastForm(
		() => saveSearchBackend,
		() => m.settings_search_saved(),
		{ failures: false }
	);

	// Follows what is stored, which a save reloads, unless picked since.
	let provider = $derived<'' | 'searxng' | 'brave'>(backend.provider);
</script>

<PageHeader>
	<h1 class="truncate text-sm font-medium">{m.nav_settings()}</h1>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h2 class="text-xl font-semibold">{m.nav_settings()}</h2>
		<Card.Root>
			<Card.Header>
				<Card.Title><h3>{m.settings_search()}</h3></Card.Title>
				<Card.Description>{m.settings_search_description()}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form {...saveSearchBackend.enhance(keepValues)} class="flex flex-col gap-6">
					<FormAlert issues={saveSearchBackend.fields.allIssues()} />
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="search-provider">{m.settings_provider()}</Field.FieldLabel>
							<FormSelect
								id="search-provider"
								name={saveSearchBackend.fields.provider.as('text').name}
								items={[
									{ value: '', label: m.settings_provider_none() },
									{ value: 'searxng', label: 'SearXNG' },
									{ value: 'brave', label: 'Brave Search' }
								]}
								bind:value={provider}
								class="w-full"
							/>
						</Field.Field>
						{#if provider === 'searxng'}
							<Field.Field>
								<Field.FieldLabel for="search-base-url">{m.settings_base_url()}</Field.FieldLabel>
								<Input
									id="search-base-url"
									{...saveSearchBackend.fields.base_url.as('url', backend.baseUrl)}
									placeholder="http://searxng.lan:8080"
									required
									autocomplete="off"
								/>
								<Field.FieldDescription>{m.settings_base_url_hint()}</Field.FieldDescription>
							</Field.Field>
						{:else if provider === 'brave'}
							<Field.Field>
								<Field.FieldLabel for="search-api-key">{m.settings_api_key()}</Field.FieldLabel>
								<Input
									id="search-api-key"
									{...saveSearchBackend.fields.api_key.as('password')}
									required={!backend.hasApiKey}
									maxlength={4096}
									autocomplete="off"
								/>
								<Field.FieldDescription>
									{backend.hasApiKey ? m.settings_api_key_keep() : m.settings_api_key_hint()}
								</Field.FieldDescription>
							</Field.Field>
						{/if}
						<Button type="submit" class="self-start" disabled={saveSearchBackend.pending > 0}>{m.save()}</Button>
					</Field.FieldGroup>
				</form>
			</Card.Content>
		</Card.Root>
	</div>
</div>
