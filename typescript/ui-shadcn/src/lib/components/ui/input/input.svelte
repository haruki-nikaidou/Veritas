<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLInputAttributes, HTMLInputTypeAttribute } from "svelte/elements";

	type InputType = Exclude<HTMLInputTypeAttribute, "file">;

	type Props = WithElementRef<
		Omit<HTMLInputAttributes, "type"> &
			({ type: "file"; files?: FileList | null } | { type?: InputType; files?: undefined })
	>;

	let {
		ref = $bindable(null),
		value = $bindable(),
		type,
		files = $bindable(),
		class: className,
		"data-slot": dataSlot = "input",
		...restProps
	}: Props = $props();

	const fileClass =
		"h-10 py-1 sm:h-9 file:inline-flex file:h-8 file:items-center file:border-0 file:bg-transparent file:text-sm file:font-medium file:text-foreground sm:file:h-7";

	const baseClass = $derived(
		dataSlot === "input-group-control"
			? "input-group__input w-full focus:[--tw-ring-shadow:0_0_#0000] [&:disabled:not(.input-group[data-disabled=true]_*)]:status-disabled"
			: "input input--full-width min-w-0"
	);
	const invalid = $derived(
		restProps["aria-invalid"] === true || restProps["aria-invalid"] === "true" ? "true" : undefined
	);
</script>

{#if type === "file"}
	<input
		bind:this={ref}
		data-slot={dataSlot}
		class={cn(baseClass, fileClass, className)}
		type="file"
		bind:files
		bind:value
		data-invalid={invalid}
		{...restProps}
	/>
{:else}
	<input
		bind:this={ref}
		data-slot={dataSlot}
		class={cn(baseClass, className)}
		{type}
		bind:value
		data-invalid={invalid}
		{...restProps}
	/>
{/if}
