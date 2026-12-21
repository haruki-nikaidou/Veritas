<script lang="ts" generics="T extends string">
	import { ComboBox } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A form field labelled `label` choosing one of `items` from a list that
	 * typing narrows, submitted as `name` (none: not submitted). An item with
	 * the empty value stands for no choice: it is shown while nothing is
	 * chosen, and clearing the field goes back to it. A `required` choice
	 * stops the form like any required field.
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

	const placeholder = $derived(items.find((item) => item.value === '')?.label ?? m.combobox_placeholder());
	const choices = $derived(items.filter((item) => item.value !== '').map((item) => ({ id: item.value, text: item.label })));

	/** Search the labels only: values are IDs and codes, which the member doesn't see. */
	const filter = (item: { text: string }, typed: string) => item.text.toLowerCase().includes(typed.trim().toLowerCase());
</script>

<ComboBox
	{id}
	labelText={label}
	{helperText}
	{placeholder}
	items={choices}
	bind:selectedId={() => value || undefined, (chosen) => (value = (chosen ?? '') as T)}
	shouldFilterItem={filter}
	clearFilterOnOpen
	emptyText={m.combobox_empty()}
	translateWithIdSelection={() => m.combobox_clear()}
	{disabled}
	{required}
	requiredInvalidText={m.combobox_required()}
/>
{#if name !== undefined}
	<!-- What the form posts: the chosen item's value, where the field shows its label. -->
	<input type="hidden" {name} value={value ?? ''} {disabled} />
{/if}
