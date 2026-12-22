<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
	import type { Snippet } from "svelte";

	let {
		ref = $bindable(null),
		checked = $bindable(false),
		indeterminate = $bindable(false),
		class: className,
		children: childrenProp,
		closeOnSelect = false,
		...restProps
	}: WithoutChildrenOrChild<DropdownMenuPrimitive.CheckboxItemProps> & {
		children?: Snippet;
	} = $props();
</script>

<DropdownMenuPrimitive.CheckboxItem
	bind:ref
	{closeOnSelect}
	bind:checked
	bind:indeterminate
	data-slot="dropdown-menu-checkbox-item"
	data-selection-mode="multiple"
	class={cn(
		"menu-item shrink-0 pe-2.5 select-none [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		className
	)}
	{...restProps}
>
	{#snippet child({ props, checked, indeterminate })}
		<div {...heroState(props)}>
			<span class="menu-item__indicator" data-slot="dropdown-menu-checkbox-item-indicator" aria-hidden="true">
				{#if indeterminate}
					<svg
						class="size-2.5"
						data-slot="menu-item-indicator--checkmark"
						viewBox="0 0 17 18"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
					>
						<line x1="2" y1="9" x2="15" y2="9" />
					</svg>
				{:else}
					<svg
						class="size-2.5"
						data-slot="menu-item-indicator--checkmark"
						viewBox="0 0 17 18"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						stroke-dasharray="22"
						stroke-dashoffset={checked ? 44 : 66}
					>
						<polyline points="1 9 7 14 15 4" />
					</svg>
				{/if}
			</span>
			{@render childrenProp?.()}
		</div>
	{/snippet}
</DropdownMenuPrimitive.CheckboxItem>
