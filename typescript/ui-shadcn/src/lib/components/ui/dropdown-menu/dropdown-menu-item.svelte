<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		inset,
		variant = "default",
		child: childProp,
		children,
		...restProps
	}: DropdownMenuPrimitive.ItemProps & {
		inset?: boolean;
		variant?: "default" | "destructive";
	} = $props();
</script>

<DropdownMenuPrimitive.Item
	bind:ref
	data-slot="dropdown-menu-item"
	data-inset={inset}
	data-variant={variant}
	class={cn(
		"menu-item shrink-0 px-2.5 select-none data-[inset=true]:ps-7 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		variant === "destructive" ? "menu-item--danger text-danger" : "menu-item--default",
		className
	)}
	{...restProps}
>
	{#snippet child({ props })}
		{#if childProp}
			{@render childProp({ props: heroState(props) })}
		{:else}
			<div {...heroState(props)}>{@render children?.()}</div>
		{/if}
	{/snippet}
</DropdownMenuPrimitive.Item>
