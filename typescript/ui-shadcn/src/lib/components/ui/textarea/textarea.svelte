<script lang="ts">
	import { cn, type WithElementRef, type WithoutChildren } from "#lib/utils.js";
	import type { HTMLTextareaAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		value = $bindable(),
		class: className,
		"data-slot": dataSlot = "textarea",
		...restProps
	}: WithoutChildren<WithElementRef<HTMLTextareaAttributes>> = $props();
</script>

<textarea
	bind:this={ref}
	data-slot={dataSlot}
	class={cn(
		dataSlot === "input-group-control"
			? "input-group__input w-full field-sizing-content min-h-16 resize-none focus:[--tw-ring-shadow:0_0_#0000] [&:disabled:not(.input-group[data-disabled=true]_*)]:status-disabled"
			: "textarea textarea--full-width flex field-sizing-content min-h-16 resize-none",
		className
	)}
	bind:value
	data-invalid={restProps["aria-invalid"] === true || restProps["aria-invalid"] === "true"
		? "true"
		: undefined}
	{...restProps}></textarea>
