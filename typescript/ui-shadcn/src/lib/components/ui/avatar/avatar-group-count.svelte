<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> = $props();
</script>

<div
	bind:this={ref}
	data-slot="avatar-group-count"
	class={cn(
		"avatar avatar--sm avatar-group__count text-xs font-medium text-default-soft-foreground [&>svg]:size-4 group-has-data-[size=lg]/avatar-group:size-10 group-has-data-[size=lg]/avatar-group:text-sm group-has-data-[size=lg]/avatar-group:[--avatar-radius:calc(var(--radius)*3)] group-has-data-[size=lg]/avatar-group:[&>svg]:size-5 group-has-data-[size=sm]/avatar-group:size-6 group-has-data-[size=sm]/avatar-group:[--avatar-radius:calc(var(--radius)*1.5)] group-has-data-[size=sm]/avatar-group:[&>svg]:size-3",
		className
	)}
	{...restProps}
>
	{@render children?.()}
</div>
