<script lang="ts" generics="T extends string">
	import { Select, SelectItem } from 'carbon-components-svelte';

	/**
	 * A form field choosing one of `items`, submitted as `name` by the native
	 * select. An item with the empty value stands for "none".
	 */
	let {
		id,
		name,
		labelText,
		helperText = '',
		items,
		value = $bindable(),
		disabled = false,
		required = false
	}: {
		id: string;
		name: string;
		labelText: string;
		helperText?: string;
		items: { value: T; label: string }[];
		value?: T | undefined;
		disabled?: boolean;
		required?: boolean;
	} = $props();
</script>

<Select
	{id}
	{name}
	{labelText}
	{helperText}
	{disabled}
	{required}
	bind:selected={() => value ?? '', (chosen) => (value = chosen as T)}
>
	{#each items as item (item.value)}
		<SelectItem value={item.value} text={item.label} />
	{/each}
</Select>
