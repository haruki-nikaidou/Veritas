<script lang="ts">
	import { agentSettings, defaultModelChoices, setAgentSettings } from '#lib/ai-agent.remote.js';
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

	<Deferred value={defaultModelChoices(settings.defaultModelId)} rows={3}>
		{#snippet children(models)}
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
					<Button type="submit" class="self-start">{m.save()}</Button>
				</Field.FieldGroup>
			</form>
		{/snippet}
	</Deferred>
</div>
