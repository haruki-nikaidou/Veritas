<script lang="ts">
	import { enhance } from '$app/forms';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		(result) => (result.done === 'settings' ? m.ai_settings_saved() : null)
	);
</script>

<div class="flex flex-col gap-6">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{m.ai_nav_system()}</h1>
		<p class="text-muted-foreground">{m.ai_system_description()}</p>
	</div>

	<Deferred value={data.models} rows={3}>
		{#snippet children(models)}
			<form
				method="POST"
				action={formAction('settings')}
				use:enhance={() =>
					({ update }) =>
						update({ reset: false })}
			>
				<Field.FieldGroup>
					<Field.Field>
						<Field.FieldLabel for="settings-system-prompt">{m.ai_settings_system_prompt()}</Field.FieldLabel>
						<Textarea
							id="settings-system-prompt"
							name="system_prompt"
							rows={8}
							maxlength={16000}
							value={data.settings.systemPrompt}
						/>
						<Field.FieldDescription>{m.ai_settings_system_prompt_hint()}</Field.FieldDescription>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="settings-default-model">{m.ai_settings_default_model()}</Field.FieldLabel>
						<FormSelect
							id="settings-default-model"
							name="default_model_id"
							value={data.settings.defaultModelId ?? ''}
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
								name="max_turns"
								type="number"
								min={1}
								max={32}
								value={data.settings.maxTurns}
								required
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="settings-max-output-tokens">
								{m.ai_settings_max_output_tokens()}
							</Field.FieldLabel>
							<Input
								id="settings-max-output-tokens"
								name="max_output_tokens"
								type="number"
								min={256}
								max={32768}
								value={data.settings.maxOutputTokens}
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
