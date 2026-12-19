<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';

	/**
	 * An on/off field of a remote form, posted as `field` = `true` or `false`
	 * either way, so the form can tell "off" from "not in this form".
	 */
	let {
		id,
		field,
		label,
		description,
		checked: initial
	}: {
		id: string;
		field: RemoteFormField<string>;
		label: string;
		description?: string | undefined;
		checked: boolean;
	} = $props();

	// Follows the page's data, which a save reloads, unless switched since.
	let checked = $derived(initial);
</script>

<Field.Field orientation="horizontal">
	<Field.FieldContent>
		<Field.FieldLabel for={id}>{label}</Field.FieldLabel>
		{#if description}
			<Field.FieldDescription>{description}</Field.FieldDescription>
		{/if}
	</Field.FieldContent>
	<Switch {id} bind:checked={() => checked, (next) => (checked = next)} />
	<input {...field.as('hidden', String(checked))} />
</Field.Field>
