<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: SelectPrimitive.ValueProps = $props();
</script>

<SelectPrimitive.Value
	bind:ref
	data-slot="select-value"
	class={cn("select__value truncate has-[>svg]:flex has-[>svg]:items-center has-[>svg]:gap-1.5", className)}
	{...restProps}
/>
