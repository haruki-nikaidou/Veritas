<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { Checkbox, FormGroup, FormHelperText, Stack, TextInput, Toggle } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of a webhook endpoint's form: its URL, the event types it
	 * gets, and, for an existing endpoint, whether it is enabled. `id`
	 * prefixes the controls' IDs; `fields` are the remote form's.
	 */
	let {
		id,
		fields,
		eventTypes,
		endpoint,
		disabled = false
	}: {
		id: string;
		/** `enabled` is read only with an `endpoint`. */
		fields: { url: RemoteFormField<string>; event_types: RemoteFormField<string[]>; enabled?: RemoteFormField<boolean> };
		/** Every event type an endpoint can subscribe to. */
		eventTypes: readonly string[];
		endpoint?: { url: string; eventTypes: readonly string[]; enabled: boolean } | undefined;
		disabled?: boolean;
	} = $props();
</script>

<TextInput
	id="{id}-url"
	{...fields.url.as('url', endpoint?.url ?? '')}
	labelText={m.webhook_url()}
	helperText={m.webhook_url_hint()}
	placeholder="https://"
	autocomplete="off"
	required
	{disabled}
/>
<FormGroup legendText={m.webhook_event_types()} noMargin>
	<Stack gap={3}>
		<FormHelperText>{m.webhook_event_types_hint()}</FormHelperText>
		<div>
			{#each eventTypes as type (type)}
				<Checkbox
					id="{id}-event-{type}"
					name={fields.event_types.as('checkbox', type).name}
					value={type}
					checked={endpoint?.eventTypes.includes(type) ?? false}
					{disabled}
				>
					<svelte:fragment slot="labelChildren"><code>{type}</code></svelte:fragment>
				</Checkbox>
			{/each}
		</div>
	</Stack>
</FormGroup>
{#if endpoint !== undefined && fields.enabled}
	<!-- No on/off text beside the switch: the label and hint say what it does. -->
	<Toggle
		id="{id}-enabled"
		name={fields.enabled.as('checkbox').name}
		toggled={endpoint.enabled}
		labelText={m.webhook_enabled()}
		helperText={m.webhook_enabled_hint()}
		labelA=""
		labelB=""
		{disabled}
	/>
{/if}

<style>
	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}
</style>
