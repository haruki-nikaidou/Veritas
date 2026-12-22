<script lang="ts">
	import { Dialog as SheetPrimitive } from "bits-ui";
	import { heroOverlay } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		children,
		child: childSnippet,
		...restProps
	}: SheetPrimitive.OverlayProps = $props();
</script>

<SheetPrimitive.Overlay
	bind:ref
	data-slot="sheet-overlay"
	class={cn("drawer__backdrop drawer__backdrop--opaque starting:opacity-0", className)}
	{...restProps}
>
	{#snippet child({ props, open })}
		<!-- `.drawer__backdrop[data-entering]` is transparent, and heroOverlay sets it for as long as the sheet is open. -->
		{#if childSnippet}
			{@render childSnippet({ props: { ...heroOverlay(props), "data-entering": undefined }, open })}
		{:else}
			<div {...heroOverlay(props)} data-entering={undefined}>{@render children?.({ open })}</div>
		{/if}
	{/snippet}
</SheetPrimitive.Overlay>
