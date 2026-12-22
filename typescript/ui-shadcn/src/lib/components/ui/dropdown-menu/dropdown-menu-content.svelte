<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import DropdownMenuPortal from "./dropdown-menu-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		sideOffset = 4,
		align = "start",
		portalProps,
		class: className,
		child: childProp,
		children,
		...restProps
	}: DropdownMenuPrimitive.ContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof DropdownMenuPortal>>;
	} = $props();
</script>

<DropdownMenuPortal {...portalProps}>
	<DropdownMenuPrimitive.Content
		bind:ref
		data-slot="dropdown-menu-content"
		{sideOffset}
		{align}
		class={cn(
			"dropdown__popover z-(--z-index-overlay) max-h-(--bits-dropdown-menu-content-available-height) w-(--bits-dropdown-menu-anchor-width) min-w-[min(13.75rem,calc(100svw-2rem))] max-w-[calc(100svw-2rem)] text-overlay-foreground [--trigger-anchor-point:var(--bits-dropdown-menu-content-transform-origin)]",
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
	</DropdownMenuPrimitive.Content>
</DropdownMenuPortal>
