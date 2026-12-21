<script lang="ts">
	import { Toggle } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';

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

<!-- The switch itself has no name: the hidden field posts its state either way. -->
<Toggle
	{id}
	labelText={label}
	helperText={description ?? ''}
	labelA=""
	labelB=""
	bind:toggled={() => checked, (next) => (checked = next)}
/>
<input {...field.as('hidden', String(checked))} />
