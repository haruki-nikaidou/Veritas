<script lang="ts">
	import { Tooltip as TooltipPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";
	import type { WithoutChildrenOrChild } from "#lib/utils.js";
	import TooltipPortal from "./tooltip-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 0,
		side = "top",
		children,
		child: childSnippet,
		arrowClasses,
		portalProps,
		...restProps
	}: TooltipPrimitive.ContentProps & {
		arrowClasses?: string;
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof TooltipPortal>>;
	} = $props();
</script>

<TooltipPortal {...portalProps}>
	<TooltipPrimitive.Content
		bind:ref
		data-slot="tooltip-content"
		{sideOffset}
		{side}
		class={cn(
			"tooltip z-(--z-index-overlay) inline-flex w-fit origin-(--bits-tooltip-content-transform-origin) items-center gap-1.5 text-overlay-foreground",
			className
		)}
		{...restProps}
	>
		{#snippet child({ props, wrapperProps, open })}
			{@const contentProps = heroOverlay(props)}
			{#if childSnippet}
				{@render childSnippet({ props: contentProps, wrapperProps, open })}
			{:else}
				<div {...wrapperProps}>
					<div {...contentProps}>
						{@render children?.()}
						<TooltipPrimitive.Arrow>
							{#snippet child({ props })}
								<div {...props}>
									<svg
										width="12"
										height="7"
										viewBox="0 0 12 7"
										class={cn("block fill-overlay stroke-border/40", arrowClasses)}
										data-side={props["data-side"]}
									>
										<path d="M0 0C5.48483 8 6.5 8 12 0Z" />
									</svg>
								</div>
							{/snippet}
						</TooltipPrimitive.Arrow>
					</div>
				</div>
			{/if}
		{/snippet}
	</TooltipPrimitive.Content>
</TooltipPortal>
