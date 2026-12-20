<script lang="ts">
	import { agentSettings, defaultModelChoices, embeddingProviders, setAgentSettings } from '#lib/ai-agent.remote.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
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

<div class="flex flex-col gap-6">
	<div class="flex flex-col gap-1">
		<h2 class="text-xl font-semibold">{m.ai_nav_system()}</h2>
		<p class="text-muted-foreground">{m.ai_system_description()}</p>
	</div>

	<Deferred
		value={Promise.all([defaultModelChoices(settings.defaultModelId), embeddingProviders()])}
		rows={3}
	>
		{#snippet children([models, providers])}
			<form {...setAgentSettings.enhance(keepValues)}>
				<Field.FieldGroup>
					<Field.Field>
						<Field.FieldLabel for="settings-system-prompt">{m.ai_settings_system_prompt()}</Field.FieldLabel>
						<Textarea
							id="settings-system-prompt"
							{...fields.system_prompt.as('text', settings.systemPrompt)}
							rows={8}
							maxlength={16000}
						/>
						<Field.FieldDescription>{m.ai_settings_system_prompt_hint()}</Field.FieldDescription>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="settings-default-model">{m.ai_settings_default_model()}</Field.FieldLabel>
						<FormSelect
							id="settings-default-model"
							name={fields.default_model_id.as('text').name}
							value={settings.defaultModelId ?? ''}
							items={[
								{ value: '', label: m.ai_settings_default_model_none() },
								...models.map((model) => ({ value: model.id, label: model.label }))
							]}
						/>
					</Field.Field>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="settings-max-turns">{m.ai_settings_max_turns()}</Field.FieldLabel>
							<Input
								id="settings-max-turns"
								{...fields.max_turns.as('text', String(settings.maxTurns))}
								type="number"
								min={1}
								max={32}
								required
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="settings-max-output-tokens">
								{m.ai_settings_max_output_tokens()}
							</Field.FieldLabel>
							<Input
								id="settings-max-output-tokens"
								{...fields.max_output_tokens.as('text', String(settings.maxOutputTokens))}
								type="number"
								min={256}
								max={32768}
								required
							/>
						</Field.Field>
					</div>
					<Field.FieldSet>
						<Field.FieldLegend>{m.ai_settings_embedding()}</Field.FieldLegend>
						<Field.FieldDescription>{m.ai_settings_embedding_hint()}</Field.FieldDescription>
						<Field.FieldGroup>
							<Field.Field>
								<Field.FieldLabel for="settings-embedding-provider">
									{m.ai_settings_embedding_provider()}
								</Field.FieldLabel>
								<FormSelect
									id="settings-embedding-provider"
									name={fields.embedding_provider_id.as('text').name}
									value={settings.embedding?.providerId ?? ''}
									items={[
										{ value: '', label: m.ai_settings_embedding_none() },
										...providers.map((provider) => ({ value: provider.id, label: provider.vendor }))
									]}
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="settings-embedding-model">{m.ai_settings_embedding_model()}</Field.FieldLabel>
								<Input
									id="settings-embedding-model"
									{...fields.embedding_model.as('text', settings.embedding?.model ?? '')}
									maxlength={256}
									placeholder="text-embedding-3-small"
								/>
							</Field.Field>
							<div class="grid gap-4 sm:grid-cols-2">
								<Field.Field>
									<Field.FieldLabel for="settings-embedding-dimensions">
										{m.ai_settings_embedding_dimensions()}
									</Field.FieldLabel>
									<Input
										id="settings-embedding-dimensions"
										{...fields.embedding_dimensions.as('text', settings.embedding?.dimensions?.toString() ?? '')}
										type="number"
										min={1}
										max={8192}
									/>
									<Field.FieldDescription>{m.ai_settings_embedding_dimensions_hint()}</Field.FieldDescription>
								</Field.Field>
								<Field.Field>
									<Field.FieldLabel for="settings-embedding-price">{m.ai_settings_embedding_price()}</Field.FieldLabel>
									<Input
										id="settings-embedding-price"
										{...fields.embedding_price.as('text', settings.embedding?.price ?? '0')}
										inputmode="decimal"
									/>
								</Field.Field>
							</div>
						</Field.FieldGroup>
					</Field.FieldSet>
					<Button type="submit" class="self-start">{m.save()}</Button>
				</Field.FieldGroup>
			</form>
		{/snippet}
	</Deferred>
</div>
