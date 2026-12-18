<script lang="ts">
	import * as Field from '#lib/components/ui/field/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';

	/**
	 * An on/off field of a form, posted as `name` = `true` or `false` either
	 * way, so the action can tell "off" from "not in this form".
	 */
	let {
		name,
		label,
		description,
		checked: initial
	}: { name: string; label: string; description?: string | undefined; checked: boolean } = $props();

	// Follows the page's data, which a save reloads, unless switched since.
	let checked = $derived(initial);
	const id = $derived(`switch-${name}`);
</script>

<Field.Field orientation="horizontal">
	<Field.FieldContent>
		<Field.FieldLabel for={id}>{label}</Field.FieldLabel>
		{#if description}
			<Field.FieldDescription>{description}</Field.FieldDescription>
		{/if}
	</Field.FieldContent>
	<Switch {id} bind:checked={() => checked, (next) => (checked = next)} />
	<input type="hidden" {name} value={String(checked)} />
</Field.Field>
