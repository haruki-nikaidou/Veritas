<script lang="ts">
	import * as Field from 'ui-shadcn/field';
	import { Switch } from 'ui-shadcn/switch';

	/** An on/off field of a remote form, posted as `name` (bound `as('checkbox')`) when on. */
	let {
		id,
		name,
		label,
		description,
		checked: initial
	}: { id: string; name: string; label: string; description?: string | undefined; checked: boolean } = $props();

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
	<Switch {id} {name} bind:checked={() => checked, (next) => (checked = next)} />
</Field.Field>
