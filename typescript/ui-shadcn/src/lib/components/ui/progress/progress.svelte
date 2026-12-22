<script lang="ts">
	import { Progress as ProgressPrimitive } from "bits-ui";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		max = 100,
		value,
		...restProps
	}: WithoutChildrenOrChild<ProgressPrimitive.RootProps> = $props();
</script>

<ProgressPrimitive.Root
	bind:ref
	data-slot="progress"
	class={cn("progress-bar progress-bar--md progress-bar--accent block h-2", className)}
	{value}
	{max}
	{...restProps}
>
	<div class="progress-bar__track h-full">
		<div
			data-slot="progress-indicator"
			class="progress-bar__fill"
			style:width={value === null ? undefined : `${(100 * (value ?? 0)) / (max ?? 1)}%`}
		></div>
	</div>
</ProgressPrimitive.Root>
