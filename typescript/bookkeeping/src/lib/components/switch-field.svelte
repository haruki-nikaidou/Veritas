<script lang="ts">
	import { Toggle } from 'carbon-components-svelte';

	/**
	 * An on/off field of a remote form, posted as `name` (bound
	 * `as('checkbox')`) when on, or not posted without a `name`. `checked`
	 * is where it starts, and follows the page's data, which a save reloads,
	 * unless switched since; `onchange` hears each switch.
	 */
	let {
		id,
		name,
		label,
		description = '',
		checked: initial,
		disabled = false,
		onchange
	}: {
		id: string;
		name?: string | undefined;
		label: string;
		description?: string | undefined;
		checked: boolean;
		disabled?: boolean;
		onchange?: (checked: boolean) => void;
	} = $props();

	let checked = $derived(initial);
</script>

<!-- The state words are left out: the label says what the switch is, in the member's language. -->
<Toggle
	{id}
	{name}
	labelText={label}
	helperText={description}
	labelA=""
	labelB=""
	{disabled}
	bind:toggled={
		() => checked,
		(next) => {
			checked = next;
			onchange?.(next);
		}
	}
/>
