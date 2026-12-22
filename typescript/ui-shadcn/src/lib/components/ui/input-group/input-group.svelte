<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...props
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> = $props();
</script>

<div
	bind:this={ref}
	data-slot="input-group"
	role="group"
	class={cn(
		"input-group input-group--full-width group/input-group relative flex min-w-0 has-[>textarea]:items-start has-[>[data-align=block-start]]:flex-col has-[>[data-align=block-end]]:flex-col has-[>[data-align=inline-start]]:[&>:is(input,textarea)]:rounded-s-none has-[>[data-align=inline-start]]:[&>:is(input,textarea)]:ps-0 has-[>[data-align=inline-end]]:[&>:is(input,textarea)]:rounded-e-none has-[>[data-align=inline-end]]:[&>:is(input,textarea)]:pe-0 has-[[data-slot=input-group-control][aria-invalid=true]]:status-invalid-field",
		className
	)}
	{...props}
>
	{@render children?.()}
</div>
