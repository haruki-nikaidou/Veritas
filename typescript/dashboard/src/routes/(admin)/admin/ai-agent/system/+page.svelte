<script lang="ts">
	import { Button, FormGroup, FormHelperText, Stack, Text, TextArea, TextInput } from 'carbon-components-svelte';
	import { agentSettings, defaultModelChoices, embeddingProviders, setAgentSettings } from '#lib/ai-agent.remote.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const settings = $derived(await agentSettings());
	const { fields } = setAgentSettings;

	toastForm(
		() => setAgentSettings,
		() => m.ai_settings_saved()
	);
</script>

<PageTitle parts={[m.ai_nav_system(), m.admin_ai_agent()]} />

<Stack gap={7}>
	<Stack gap={2}>
		<Text tag="h2" type="heading-03">{m.ai_nav_system()}</Text>
		<Text color="secondary">{m.ai_system_description()}</Text>
	</Stack>

	<Deferred
		value={Promise.all([defaultModelChoices(settings.defaultModelId), embeddingProviders()])}
		rows={3}
	>
		{#snippet children([models, providers])}
			<form {...setAgentSettings.enhance(keepValues)}>
				<Stack gap={6}>
					<TextArea
						id="settings-system-prompt"
						{...fields.system_prompt.as('text', settings.systemPrompt)}
						labelText={m.ai_settings_system_prompt()}
						helperText={m.ai_settings_system_prompt_hint()}
						rows={8}
						maxlength={16000}
					/>
					<FormSelect
						id="settings-default-model"
						name={fields.default_model_id.as('text').name}
						labelText={m.ai_settings_default_model()}
						value={settings.defaultModelId ?? ''}
						items={[
							{ value: '', label: m.ai_settings_default_model_none() },
							...models.map((model) => ({ value: model.id, label: model.label }))
						]}
					/>
					<div class="pair">
						<TextInput
							id="settings-max-turns"
							{...fields.max_turns.as('text', String(settings.maxTurns))}
							type="number"
							labelText={m.ai_settings_max_turns()}
							min={1}
							max={32}
							required
						/>
						<TextInput
							id="settings-max-output-tokens"
							{...fields.max_output_tokens.as('text', String(settings.maxOutputTokens))}
							type="number"
							labelText={m.ai_settings_max_output_tokens()}
							min={256}
							max={32768}
							required
						/>
					</div>
					<FormGroup legendText={m.ai_settings_embedding()} noMargin>
						<Stack gap={6}>
							<FormHelperText>{m.ai_settings_embedding_hint()}</FormHelperText>
							<FormSelect
								id="settings-embedding-provider"
								name={fields.embedding_provider_id.as('text').name}
								labelText={m.ai_settings_embedding_provider()}
								value={settings.embedding?.providerId ?? ''}
								items={[
									{ value: '', label: m.ai_settings_embedding_none() },
									...providers.map((provider) => ({ value: provider.id, label: provider.vendor }))
								]}
							/>
							<TextInput
								id="settings-embedding-model"
								{...fields.embedding_model.as('text', settings.embedding?.model ?? '')}
								labelText={m.ai_settings_embedding_model()}
								maxlength={256}
								placeholder="text-embedding-3-small"
							/>
							<div class="pair">
								<TextInput
									id="settings-embedding-dimensions"
									{...fields.embedding_dimensions.as('text', settings.embedding?.dimensions?.toString() ?? '')}
									type="number"
									labelText={m.ai_settings_embedding_dimensions()}
									helperText={m.ai_settings_embedding_dimensions_hint()}
									min={1}
									max={8192}
								/>
								<TextInput
									id="settings-embedding-price"
									{...fields.embedding_price.as('text', settings.embedding?.price ?? '0')}
									labelText={m.ai_settings_embedding_price()}
									inputmode="decimal"
								/>
							</div>
						</Stack>
					</FormGroup>
					<div>
						<Button type="submit">{m.save()}</Button>
					</div>
				</Stack>
			</form>
		{/snippet}
	</Deferred>
</Stack>

<style>
	.pair {
		display: grid;
		gap: var(--cds-spacing-05);
		grid-template-columns: minmax(0, 1fr);
	}

	@media (min-width: 42rem) {
		.pair {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
