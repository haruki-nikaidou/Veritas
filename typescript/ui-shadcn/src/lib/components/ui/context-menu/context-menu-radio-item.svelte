<script lang="ts">
	import { ContextMenu as ContextMenuPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn, type WithoutChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		inset,
		children: childrenProp,
		closeOnSelect = false,
		...restProps
	}: WithoutChild<ContextMenuPrimitive.RadioItemProps> & {
		inset?: boolean;
	} = $props();
</script>

<ContextMenuPrimitive.RadioItem
	bind:ref
	{closeOnSelect}
	data-slot="context-menu-radio-item"
	data-selection-mode="single"
	data-inset={inset}
	class={cn(
		"menu-item shrink-0 pe-2.5 select-none [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		className
	)}
	{...restProps}
>
	{#snippet child({ props, checked })}
		<div {...heroState(props)}>
			<span class="menu-item__indicator" aria-hidden="true">
				<svg class="size-2" data-slot="menu-item-indicator--dot" viewBox="0 0 16 16" fill="currentColor">
					<path fill-rule="evenodd" clip-rule="evenodd" d="M8 15A7 7 0 1 0 8 1a7 7 0 0 0 0 14" />
				</svg>
			</span>
			{@render childrenProp?.({ checked })}
		</div>
	{/snippet}
</ContextMenuPrimitive.RadioItem>
