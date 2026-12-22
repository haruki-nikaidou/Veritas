<script lang="ts">
	import { LinkPreview as HoverCardPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import HoverCardPortal from "./hover-card-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		side = "bottom",
		sideOffset = 4,
		align = "center",
		portalProps,
		children,
		child: childSnippet,
		...restProps
	}: HoverCardPrimitive.ContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof HoverCardPortal>>;
	} = $props();
</script>

<HoverCardPortal {...portalProps}>
	<HoverCardPrimitive.Content
		bind:ref
		data-slot="hover-card-content"
		{side}
		{sideOffset}
		{align}
		class={cn(
			"popover popover__dialog z-(--z-index-overlay) w-72 origin-(--bits-link-preview-content-transform-origin) text-overlay-foreground",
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
	</HoverCardPrimitive.Content>
</HoverCardPortal>
