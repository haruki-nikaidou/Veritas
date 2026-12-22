<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { ArrowDown01Icon } from '@hugeicons/core-free-icons';
	import { cn, type WithoutChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		children,
		size = "default",
		...restProps
	}: WithoutChild<SelectPrimitive.TriggerProps> & {
		size?: "sm" | "default";
	} = $props();
</script>

<SelectPrimitive.Trigger
	bind:ref
	data-slot="select-trigger"
	data-size={size}
	class={cn(
		"select__trigger group/select-trigger w-fit items-center whitespace-nowrap data-placeholder:text-field-placeholder aria-invalid:status-invalid-field aria-invalid:bg-field-focus [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		size === "sm" && "min-h-8 py-1",
		className
	)}
	{...restProps}
>
	{@render children?.()}
	<HugeiconsIcon
		icon={ArrowDown01Icon}
		strokeWidth={2}
		class="select__indicator size-4 group-data-[state=open]/select-trigger:rotate-180"
	/>
</SelectPrimitive.Trigger>
