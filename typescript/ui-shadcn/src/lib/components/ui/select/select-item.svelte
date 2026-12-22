<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn, type WithoutChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		value,
		label,
		children: childrenProp,
		...restProps
	}: WithoutChild<SelectPrimitive.ItemProps> = $props();
</script>

<SelectPrimitive.Item
	bind:ref
	{value}
	{label}
	data-slot="select-item"
	class={cn(
		"list-box-item ps-2.5 select-none [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4",
		// HeroUI fills it on hover devices only; focus stays on the trigger, so no ring shows it either.
		"data-[hovered=true]:bg-default",
		className
	)}
	{...restProps}
>
	{#snippet child({ props, selected, highlighted })}
		<div {...heroState(props)}>
			<span data-slot="label" class="flex flex-1 items-center gap-2">
				{#if childrenProp}
					{@render childrenProp({ selected, highlighted })}
				{:else}
					{label || value}
				{/if}
			</span>
			<span class="list-box-item__indicator" data-slot="list-box-item-indicator" aria-hidden="true">
				<svg
					class="size-2.5"
					data-slot="list-box-item-indicator--checkmark"
					viewBox="0 0 17 18"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					stroke-dasharray="22"
					stroke-dashoffset={selected ? 44 : 66}
				>
					<polyline points="1 9 7 14 15 4" />
				</svg>
			</span>
		</div>
	{/snippet}
</SelectPrimitive.Item>
