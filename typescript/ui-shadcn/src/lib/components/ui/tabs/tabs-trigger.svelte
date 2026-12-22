<script lang="ts">
	import { Tabs as TabsPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		child: childProp,
		children,
		...restProps
	}: TabsPrimitive.TriggerProps = $props();
</script>

<TabsPrimitive.Trigger
	bind:ref
	data-slot="tabs-trigger"
	class={cn(
		"tabs__tab gap-1.5 whitespace-nowrap [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
		childProp && "data-[selected=true]:bg-segment data-[selected=true]:shadow-surface",
		className
	)}
	{...restProps}
>
	{#snippet child({ props })}
		{#if childProp}
			{@render childProp({ props: heroState(props) })}
		{:else}
			<button {...heroState(props)}>
				{#if props["data-state"] === "active"}
					<span class="tabs__indicator" data-slot="tabs-indicator" aria-hidden="true"></span>
				{/if}
				{@render children?.()}
			</button>
		{/if}
	{/snippet}
</TabsPrimitive.Trigger>
