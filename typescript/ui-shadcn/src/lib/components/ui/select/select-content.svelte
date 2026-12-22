<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChild } from "#lib/utils.js";
	import type { WithoutChildrenOrChild } from "#lib/utils.js";
	import SelectPortal from "./select-portal.svelte";
	import SelectScrollDownButton from "./select-scroll-down-button.svelte";
	import SelectScrollUpButton from "./select-scroll-up-button.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 4,
		portalProps,
		children,
		preventScroll = true,
		...restProps
	}: WithoutChild<SelectPrimitive.ContentProps> & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof SelectPortal>>;
	} = $props();
</script>

<SelectPortal {...portalProps}>
	<SelectPrimitive.Content
		bind:ref
		{sideOffset}
		{preventScroll}
		data-slot="select-content"
		class={cn(
			"select__popover z-(--z-index-overlay) max-h-(--bits-select-content-available-height) max-w-[calc(100svw-2rem)] text-overlay-foreground [--trigger-width:max(9rem,var(--bits-select-anchor-width))] [--trigger-anchor-point:var(--bits-select-content-transform-origin)]",
			className
		)}
		{...restProps}
	>
		{#snippet child({ props, wrapperProps })}
			<div {...wrapperProps}>
				<div {...heroOverlay(props)}>
					<SelectScrollUpButton />
					<SelectPrimitive.Viewport data-slot="list-box" class="list-box">
						{@render children?.()}
					</SelectPrimitive.Viewport>
					<SelectScrollDownButton />
				</div>
			</div>
		{/snippet}
	</SelectPrimitive.Content>
</SelectPortal>
