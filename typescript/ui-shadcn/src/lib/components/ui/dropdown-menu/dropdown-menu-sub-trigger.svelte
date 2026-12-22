<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { heroState } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		inset,
		child: childProp,
		children,
		...restProps
	}: DropdownMenuPrimitive.SubTriggerProps & {
		inset?: boolean;
	} = $props();
</script>

<DropdownMenuPrimitive.SubTrigger
	bind:ref
	data-slot="dropdown-menu-sub-trigger"
	data-has-submenu="true"
	data-inset={inset}
	class={cn(
		"menu-item shrink-0 ps-2.5 select-none aria-expanded:bg-default data-[inset=true]:ps-7 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		className
	)}
	{...restProps}
>
	{#snippet child({ props })}
		{#if childProp}
			{@render childProp({ props: heroState(props) })}
		{:else}
			<div {...heroState(props)}>
				{@render children?.()}
				<span
					class="menu-item__indicator menu-item__indicator--submenu"
					data-slot="submenu-indicator"
					aria-hidden="true"
				>
					<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2} class="size-3.5 rtl:rotate-180" />
				</span>
			</div>
		{/if}
	{/snippet}
</DropdownMenuPrimitive.SubTrigger>
