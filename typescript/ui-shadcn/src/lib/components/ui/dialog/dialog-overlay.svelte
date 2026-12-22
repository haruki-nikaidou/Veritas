<script lang="ts">
	import { Dialog as DialogPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		children,
		child: childSnippet,
		...restProps
	}: DialogPrimitive.OverlayProps = $props();
</script>

<DialogPrimitive.Overlay
	bind:ref
	data-slot="dialog-overlay"
	class={cn("modal__backdrop modal__backdrop--opaque", className)}
	{...restProps}
>
	{#snippet child({ props, open })}
		{#if childSnippet}
			{@render childSnippet({ props: heroOverlay(props), open })}
		{:else}
			<div {...heroOverlay(props)}>{@render children?.({ open })}</div>
		{/if}
	{/snippet}
</DialogPrimitive.Overlay>
