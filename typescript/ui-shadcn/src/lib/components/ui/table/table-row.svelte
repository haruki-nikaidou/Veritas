<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLTableRowElement>> = $props();
</script>

<tr
	bind:this={ref}
	data-slot="table-row"
	class={cn("table__row has-aria-expanded:[&>td]:bg-surface/40", className)}
	data-selected={restProps["data-state"] === "selected" ? "true" : undefined}
	{...restProps}
>
	{@render children?.()}
</tr>
