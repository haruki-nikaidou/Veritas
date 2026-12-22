<script lang="ts">
	import { Dialog as DialogPrimitive } from "bits-ui";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { Cancel01Icon } from '@hugeicons/core-free-icons';
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import DialogOverlay from "./dialog-overlay.svelte";
	import DialogPortal from "./dialog-portal.svelte";
	import type { Snippet } from "svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		portalProps,
		children,
		showCloseButton = true,
		...restProps
	}: WithoutChildrenOrChild<DialogPrimitive.ContentProps> & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof DialogPortal>>;
		children: Snippet;
		showCloseButton?: boolean;
	} = $props();
</script>

<DialogPortal {...portalProps}>
	<DialogOverlay>
		<div class="modal__container">
			<DialogPrimitive.Content
				bind:ref
				data-slot="dialog-content"
				data-placement="center"
				class={cn(
					"modal__dialog modal__dialog--md modal__dialog--scroll-inside gap-5 overflow-y-auto overscroll-contain scrollbar text-sm text-overlay-foreground",
					className
				)}
				{...restProps}
			>
				{#snippet child({ props })}
					<div {...heroOverlay(props)}>
						{@render children?.()}
						{#if showCloseButton}
							<DialogPrimitive.Close
								type="button"
								data-slot="dialog-close"
								class="close-button close-button--default modal__close-trigger absolute"
							>
								<HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} />
								<span class="sr-only">Close</span>
							</DialogPrimitive.Close>
						{/if}
					</div>
				{/snippet}
			</DialogPrimitive.Content>
		</div>
	</DialogOverlay>
</DialogPortal>
