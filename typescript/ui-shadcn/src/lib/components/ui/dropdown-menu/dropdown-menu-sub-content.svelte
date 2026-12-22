<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import DropdownMenuPortal from "./dropdown-menu-portal.svelte";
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
	}: DropdownMenuPrimitive.SubContentProps & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof DropdownMenuPortal>>;
	} = $props();
</script>

<DropdownMenuPortal {...portalProps}>
	<DropdownMenuPrimitive.SubContent
		bind:ref
		data-slot="dropdown-menu-sub-content"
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
	</DropdownMenuPrimitive.SubContent>
</DropdownMenuPortal>
