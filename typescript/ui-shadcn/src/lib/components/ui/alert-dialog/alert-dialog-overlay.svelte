<script lang="ts">
	import { AlertDialog as AlertDialogPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		children,
		child: childSnippet,
		...restProps
	}: AlertDialogPrimitive.OverlayProps = $props();
</script>

<AlertDialogPrimitive.Overlay
	bind:ref
	data-slot="alert-dialog-overlay"
	class={cn("alert-dialog__backdrop alert-dialog__backdrop--opaque", className)}
	{...restProps}
>
	{#snippet child({ props, open })}
		{#if childSnippet}
			{@render childSnippet({ props: heroOverlay(props), open })}
		{:else}
			<div {...heroOverlay(props)}>{@render children?.({ open })}</div>
		{/if}
	{/snippet}
</AlertDialogPrimitive.Overlay>
