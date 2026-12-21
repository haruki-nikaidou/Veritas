<script lang="ts" generics="T extends string">
	import { Select, SelectItem } from 'carbon-components-svelte';

	/**
	 * A form field choosing one of `items`, submitted as `name`: a native
	 * `<select>`, so the browser posts and checks it itself. `id` is the
	 * select's, for a label's `for`, or `labelText` labels it in place. An
	 * item with the empty value stands for "nothing chosen"; without one, a
	 * field with no `value` starts on a hidden empty choice, so a `required`
	 * one still makes the member pick.
	 */
	let {
		id,
		name,
		items,
		value = $bindable(),
		disabled = false,
		required = false,
		labelText,
		helperText,
		class: className
	}: {
		id: string;
		name: string;
		items: { value: T; label: string }[];
		value?: T | undefined;
		disabled?: boolean;
		required?: boolean;
		labelText?: string | undefined;
		helperText?: string | undefined;
		class?: string;
	} = $props();

	// Decided on the first render only: the empty choice must not vanish once one is made.
	const unchosen = (() => value === undefined && !items.some((item) => item.value === ''))();
</script>

<Select
	{id}
	{name}
	{disabled}
	{required}
	labelText={labelText ?? ''}
	helperText={helperText ?? ''}
	class={className}
	bind:selected={() => value ?? '', (chosen) => (value = chosen as T)}
>
	{#if unchosen}
		<SelectItem value="" text="" hidden disabled />
	{/if}
	{#each items as item (item.value)}
		<SelectItem value={item.value} text={item.label} />
	{/each}
</Select>