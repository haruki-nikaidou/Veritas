<script lang="ts">
	import { AlertDialog as AlertDialogPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn, type WithoutChild, type WithoutChildrenOrChild } from "#lib/utils.js";
	import AlertDialogOverlay from "./alert-dialog-overlay.svelte";
	import AlertDialogPortal from "./alert-dialog-portal.svelte";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		size = "default",
		portalProps,
		children,
		...restProps
	}: WithoutChild<AlertDialogPrimitive.ContentProps> & {
		size?: "default" | "sm";
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof AlertDialogPortal>>;
	} = $props();
</script>

<AlertDialogPortal {...portalProps}>
	<AlertDialogOverlay>
		<div class="alert-dialog__container">
			<AlertDialogPrimitive.Content
				bind:ref
				data-slot="alert-dialog-content"
				data-size={size}
				data-placement="center"
				class={cn(
					"alert-dialog__dialog group/alert-dialog-content gap-5 overflow-y-auto overscroll-contain scrollbar text-sm text-overlay-foreground",
					size === "sm" ? "alert-dialog__dialog--xs" : "alert-dialog__dialog--md",
					className
				)}
				{...restProps}
			>
				{#snippet child({ props })}
					<div {...heroOverlay(props)}>{@render children?.()}</div>
				{/snippet}
			</AlertDialogPrimitive.Content>
		</div>
	</AlertDialogOverlay>
</AlertDialogPortal>
