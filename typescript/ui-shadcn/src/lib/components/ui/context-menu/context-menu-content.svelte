<script lang="ts">
	import { ContextMenu as ContextMenuPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";
	import type { WithoutChildrenOrChild } from "#lib/utils.js";
	import ContextMenuPortal from "./context-menu-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		portalProps,
		class: className,
		child: childProp,
		children,
		...restProps
	}: ContextMenuPrimitive.ContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof ContextMenuPortal>>;
	} = $props();
</script>

<ContextMenuPortal {...portalProps}>
	<ContextMenuPrimitive.Content
		bind:ref
		data-slot="context-menu-content"
		class={cn(
			"dropdown__popover z-(--z-index-overlay) max-h-(--bits-context-menu-content-available-height) min-w-[min(13.75rem,calc(100svw-2rem))] max-w-[calc(100svw-2rem)] text-overlay-foreground [--trigger-anchor-point:var(--bits-context-menu-content-transform-origin)]",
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
	</ContextMenuPrimitive.Content>
</ContextMenuPortal>
