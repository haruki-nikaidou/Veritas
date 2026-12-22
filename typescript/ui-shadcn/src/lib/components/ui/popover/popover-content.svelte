<script lang="ts">
	import { Popover as PopoverPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import PopoverPortal from "./popover-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 4,
		align = "center",
		portalProps,
		children,
		child: childSnippet,
		...restProps
	}: PopoverPrimitive.ContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof PopoverPortal>>;
	} = $props();
</script>

<PopoverPortal {...portalProps}>
	<PopoverPrimitive.Content
		bind:ref
		data-slot="popover-content"
		{sideOffset}
		{align}
		class={cn(
			"popover popover__dialog z-(--z-index-overlay) flex w-72 origin-(--bits-popover-content-transform-origin) flex-col gap-4 text-overlay-foreground",
			className
		)}
		{...restProps}
	>
		{#snippet child({ props, wrapperProps, open })}
			{#if childSnippet}
				{@render childSnippet({ props: heroOverlay(props), wrapperProps, open })}
			{:else}
				<div {...wrapperProps}>
					<div {...heroOverlay(props)}>{@render children?.()}</div>
				</div>
			{/if}
		{/snippet}
	</PopoverPrimitive.Content>
</PopoverPortal>
