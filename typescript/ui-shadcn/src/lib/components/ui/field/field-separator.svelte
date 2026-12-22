<script lang="ts">
	import { Separator } from "#lib/components/ui/separator/index.js";
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { Snippet } from "svelte";
	import type { HTMLAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> & {
		children?: Snippet;
	} = $props();

	const hasContent = $derived(!!children);
</script>

<div
	bind:this={ref}
	data-slot="field-separator"
	data-content={hasContent}
	class={cn("-my-2 flex h-5 items-center gap-2 text-sm", className)}
	{...restProps}
>
	<Separator class="flex-1" />
	{#if children}
		<span class="shrink-0 text-muted" data-slot="field-separator-content">
			{@render children()}
		</span>
		<Separator decorative class="flex-1" />
	{/if}
</div>
