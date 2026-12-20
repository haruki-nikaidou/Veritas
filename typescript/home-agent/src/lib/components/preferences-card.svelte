<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import ReasoningSlider from '#lib/components/chat/reasoning-slider.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { options, savePreferences } from '#lib/sessions.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import { levelFor, type ReasoningLevel } from '#lib/views.js';

	/**
	 * What the member's new conversations start with. Starting or changing a
	 * conversation keeps its model and thinking level here too.
	 */
	const choices = $derived(await options());

	toastForm(
		() => savePreferences,
		() => m.settings_preferences_saved(),
		{ failures: false }
	);

	const modelOf = (id: string) => choices.models.find((item) => item.id === (id || choices.defaultModelId));

	// Follow what is stored, which a save reloads, unless picked since.
	let model = $derived(choices.models.some((item) => item.id === choices.preferences.modelId) ? (choices.preferences.modelId ?? '') : '');
	let reasoning = $derived<ReasoningLevel | null>(levelFor(modelOf(model), choices.preferences.reasoning));
</script>

<Card.Root>
	<Card.Header>
		<Card.Title><h3>{m.settings_preferences()}</h3></Card.Title>
		<Card.Description>{m.settings_preferences_description()}</Card.Description>
	</Card.Header>
	<Card.Content>
		<form {...savePreferences.enhance(keepValues)} class="flex flex-col gap-6">
			<FormAlert issues={savePreferences.fields.allIssues()} />
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="preferences-model">{m.composer_model()}</Field.FieldLabel>
					<FormSelect
						id="preferences-model"
						name={savePreferences.fields.model.as('text').name}
						items={[
							{ value: '', label: m.session_default_model() },
							...choices.models.map((item) => ({ value: item.id, label: item.name }))
						]}
						bind:value={
							() => model,
							(next) => {
								model = next;
								// A level the new model does not take falls back to its own.
								reasoning = levelFor(modelOf(next), reasoning);
							}
						}
						class="w-full"
					/>
				</Field.Field>
				<Field.FieldSet>
					<Field.FieldLegend variant="label">{m.reasoning()}</Field.FieldLegend>
					<Field.FieldDescription>{m.reasoning_description()}</Field.FieldDescription>
					<ReasoningSlider
						model={modelOf(model)}
						bind:value={reasoning}
						name={savePreferences.fields.reasoning.as('text').name}
					/>
				</Field.FieldSet>
				<Button type="submit" class="self-start" disabled={savePreferences.pending > 0}>{m.save()}</Button>
			</Field.FieldGroup>
		</form>
	</Card.Content>
</Card.Root>
