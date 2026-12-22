<script lang="ts">
	import { ContextMenu as ContextMenuPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import ContextMenuPortal from "./context-menu-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		align = "start",
		alignOffset = -3,
		portalProps,
		child: childProp,
		children,
		...restProps
	}: ContextMenuPrimitive.SubContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof ContextMenuPortal>>;
	} = $props();
</script>

<ContextMenuPortal {...portalProps}>
	<ContextMenuPrimitive.SubContent
		bind:ref
		data-slot="context-menu-sub-content"
		{align}
		{alignOffset}
		class={cn(
			"dropdown__popover z-(--z-index-overlay) max-h-(--bits-menu-content-available-height) min-w-36 max-w-[calc(100svw-2rem)] text-overlay-foreground [--trigger-anchor-point:var(--bits-menu-content-transform-origin)]",
			className
		)}
		{...restProps}
	>
		{#snippet child({ props, wrapperProps, open })}
			{#if childProp}
				{@render childProp({ props: heroOverlay(props), wrapperProps, open })}
			{:else}
				<div {...wrapperProps}>
					<div {...heroOverlay(props)}>
						<div class="dropdown__menu" data-slot="dropdown-menu">{@render children?.()}</div>
					</div>
				</div>
			{/if}
		{/snippet}
	</ContextMenuPrimitive.SubContent>
</ContextMenuPortal>
