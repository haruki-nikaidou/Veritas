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

	type Choice = { id: T; text: string };

	const placeholder = $derived(items.find((item) => item.value === '')?.label ?? m.combobox_placeholder());

	/**
	 * The items Carbon lists, in the same array for as long as they are the
	 * same. Carbon's `ComboBox` updates its own state whenever it is handed
	 * another array, and while two batches of updates overlap (a saved form
	 * reloads the page's data and refreshes its queries apart) Svelte
	 * computes a `$derived` again for each of them: an array made anew each
	 * time never settled, and the page failed with
	 * `effect_update_depth_exceeded`.
	 */
	let listed: Choice[] = [];
	const choices = $derived.by(() => {
		const next = items.filter((item) => item.value !== '').map((item) => ({ id: item.value, text: item.label }));
		const same =
			next.length === listed.length &&
			next.every((choice, i) => choice.id === listed[i]?.id && choice.text === listed[i]?.text);
		if (!same) listed = next;
		return listed;
	});
	/** The chosen item's label: what the field holds while its list is closed. */
	const chosen = $derived(choices.find((choice) => choice.id === value)?.text);

	/**
	 * Search the labels only: values are IDs and codes, which the member
	 * doesn't see. The chosen item's own label is no search: the list opens
	 * while the field still holds it, and stays as drawn when the field is
	 * then cleared for typing.
	 */
	const filter = (item: { text: string }, typed: string) =>
		typed === chosen || item.text.toLowerCase().includes(typed.trim().toLowerCase());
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
