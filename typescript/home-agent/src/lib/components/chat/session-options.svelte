<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { SlidersHorizontalIcon } from '@hugeicons/core-free-icons';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import ReasoningSlider from '#lib/components/chat/reasoning-slider.svelte';
	import SessionFields from '#lib/components/chat/session-fields.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import { Button } from 'ui-shadcn/button';
	import { Checkbox } from 'ui-shadcn/checkbox';
	import * as Field from 'ui-shadcn/field';
	import * as Sheet from 'ui-shadcn/sheet';
	import { m } from '#lib/paraglide/messages.js';
	import { options, updateSession } from '#lib/sessions.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import { levelFor, type ReasoningLevel, type SessionView } from '#lib/views.js';

	/** The session's model, thinking level, toolsets and internet access, in a sheet. */
	let { session }: { session: SessionView } = $props();

	const save = updateSession.for('options');
	let open = $state(false);
	let tried = $state(false);

	toastForm(
		() => save,
		() => m.session_options_saved(),
		{ failures: false }
	);

	// Each opening starts from the session as it is.
	let model = $derived(session.modelId ?? '');
	let reasoning = $derived<ReasoningLevel | null>(session.reasoning);
</script>

<Sheet.Root
	bind:open={
		() => open,
		(next) => {
			open = next;
			save.fields.set({});
			model = session.modelId ?? '';
			reasoning = session.reasoning;
			tried = false;
		}
	}
>
	<Sheet.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon-sm" title={m.session_options()} aria-label={m.session_options()}>
				<HugeiconsIcon icon={SlidersHorizontalIcon} strokeWidth={2} />
			</Button>
		{/snippet}
	</Sheet.Trigger>
	<Sheet.Content class="overflow-y-auto">
		<Sheet.Header>
			<Sheet.Title>{m.session_options()}</Sheet.Title>
			<Sheet.Description>{m.session_options_description()}</Sheet.Description>
		</Sheet.Header>
		<Deferred value={options()}>
			{#snippet children(choices)}
				<form
					{...save.enhance(async ({ submit }) => {
						tried = true;
						if (await submit()) open = false;
					})}
					class="flex flex-col gap-6 px-4 pb-4"
				>
					<SessionFields fields={save.fields} {session} keep="title" />
					<FormAlert issues={tried ? save.fields.allIssues() : undefined} />
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="session-model">{m.composer_model()}</Field.FieldLabel>
							<FormSelect
								id="session-model"
								name={save.fields.model.as('text').name}
								items={[
									{ value: '', label: m.session_default_model() },
									...choices.models.map((item) => ({ value: item.id, label: item.name }))
								]}
								bind:value={
									() => model,
									(next) => {
										model = next;
										// A level the new model does not take falls back to its own.
										reasoning = levelFor(
											choices.models.find((item) => item.id === (next || choices.defaultModelId)),
											reasoning
										);
									}
								}
								class="w-full"
							/>
						</Field.Field>
						<Field.FieldSet>
							<Field.FieldLegend variant="label">{m.reasoning()}</Field.FieldLegend>
							<Field.FieldDescription>{m.reasoning_description()}</Field.FieldDescription>
							<ReasoningSlider
								model={choices.models.find((item) => item.id === (model || choices.defaultModelId))}
								bind:value={reasoning}
								name={save.fields.reasoning.as('text').name}
							/>
						</Field.FieldSet>
						<Field.FieldSet>
							<Field.FieldLegend variant="label">{m.composer_toolsets_title()}</Field.FieldLegend>
							<Field.FieldDescription>{m.composer_toolsets_description()}</Field.FieldDescription>
							<Field.FieldGroup class="gap-3">
								{#each choices.toolsets as toolset (toolset.namespace)}
									<Field.Field orientation="horizontal">
										<Checkbox
											id="session-toolset-{toolset.namespace}"
											name={save.fields.toolsets.as('checkbox', toolset.namespace).name}
											value={toolset.namespace}
											checked={session.toolsets.includes(toolset.namespace)}
										/>
										<Field.FieldContent>
											<Field.FieldLabel for="session-toolset-{toolset.namespace}">
												<code class="text-xs">{toolset.namespace}</code>
											</Field.FieldLabel>
											<Field.FieldDescription>{toolset.description}</Field.FieldDescription>
										</Field.FieldContent>
									</Field.Field>
								{/each}
							</Field.FieldGroup>
						</Field.FieldSet>
						<SwitchField
							id="session-internet"
							name={save.fields.internet.as('checkbox').name}
							label={m.composer_internet()}
							description={m.session_internet_description()}
							checked={session.internet}
						/>
					</Field.FieldGroup>
					<Button type="submit" class="self-start" disabled={save.pending > 0}>{m.save()}</Button>
				</form>
			{/snippet}
		</Deferred>
	</Sheet.Content>
</Sheet.Root>
