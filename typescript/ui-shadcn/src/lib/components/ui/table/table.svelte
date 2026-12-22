<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLTableAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLTableAttributes> = $props();
</script>

<div data-slot="table-container" class="table-root table-root--primary">
	<div class="table__scroll-container">
		<table bind:this={ref} data-slot="table" class={cn("table__content caption-bottom", className)} {...restProps}>
			{@render children?.()}
		</table>
	</div>
</div>
