<script lang="ts" generics="T extends string">
	import { Select, SelectItem } from 'carbon-components-svelte';

	/**
	 * A form field labelled `label` choosing one of `items`, submitted as
	 * `name` (none: not submitted). An item with the empty value stands for
	 * no choice.
	 */
	let {
		id,
		name,
		label,
		helperText = '',
		items,
		value = $bindable(),
		disabled = false,
		required = false
	}: {
		id: string;
		name?: string | undefined;
		label: string;
		helperText?: string;
		items: { value: T; label: string }[];
		value?: T | undefined;
		disabled?: boolean;
		required?: boolean;
	} = $props();
</script>

<Select {id} {name} labelText={label} {helperText} {disabled} {required} bind:selected={value}>
	{#each items as item (item.value)}
		<SelectItem value={item.value} text={item.label} />
	{/each}
</Select>
