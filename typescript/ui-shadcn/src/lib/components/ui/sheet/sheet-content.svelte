<script lang="ts" module>
	export type Side = "top" | "right" | "bottom" | "left";

	const sideClass: Record<Side, string> = {
		top: "drawer__content--top",
		right: "drawer__content--right",
		bottom: "drawer__content--bottom",
		left: "drawer__content--left",
	};
</script>

<script lang="ts">
	import { Dialog as SheetPrimitive } from "bits-ui";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { Cancel01Icon } from '@hugeicons/core-free-icons';
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import SheetOverlay from "./sheet-overlay.svelte";
	import SheetPortal from "./sheet-portal.svelte";
	import type { Snippet } from "svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		side = "right",
		showCloseButton = true,
		portalProps,
		children,
		...restProps
	}: WithoutChildrenOrChild<SheetPrimitive.ContentProps> & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof SheetPortal>>;
		side?: Side;
		showCloseButton?: boolean;
		children: Snippet;
	} = $props();
</script>

<SheetPortal {...portalProps}>
	<SheetOverlay />
	<SheetPrimitive.Content
		bind:ref
		data-slot="sheet-content"
		data-side={side}
		class={cn(
			"drawer__dialog p-0 text-sm text-overlay-foreground data-[side=top]:overflow-y-auto data-[side=bottom]:overflow-y-auto",
			className
		)}
		{...restProps}
	>
		{#snippet child({ props, open })}
			<div
				class={["drawer__content", sideClass[side]]}
				data-entering={open ? "true" : undefined}
				data-exiting={open ? undefined : "true"}
			>
				<div {...heroOverlay(props)} data-placement={side}>
					{@render children?.()}
					{#if showCloseButton}
						<SheetPrimitive.Close
							type="button"
							data-slot="sheet-close"
							class="close-button close-button--default drawer__close-trigger absolute"
						>
							<HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} />
							<span class="sr-only">Close</span>
						</SheetPrimitive.Close>
					{/if}
				</div>
			</div>
		{/snippet}
	</SheetPrimitive.Content>
</SheetPortal>
