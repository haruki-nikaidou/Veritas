<script lang="ts" module>
	import { tv, type VariantProps } from "tailwind-variants";

	export const tabsListVariants = tv({
		base: "tabs__list rounded-[inherit]",
		variants: {
			variant: {
				default: "",
				line: "",
			},
		},
		defaultVariants: {
			variant: "default",
		},
	});

	export type TabsListVariant = VariantProps<typeof tabsListVariants>["variant"];
</script>

<script lang="ts">
	import { Tabs as TabsPrimitive } from "bits-ui";
	import { cn } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		variant = "default",
		class: className,
		child: childProp,
		children,
		...restProps
	}: TabsPrimitive.ListProps & {
		variant?: TabsListVariant;
	} = $props();
</script>

<TabsPrimitive.List
	bind:ref
	data-slot="tabs-list"
	data-variant={variant}
	class={cn(tabsListVariants({ variant }), className)}
	{...restProps}
>
	{#snippet child({ props })}
		<div
			class={cn("contents", variant === "line" && "tabs--secondary")}
			data-orientation={props["data-orientation"]}
		>
			<div class="tabs__list-container h-fit w-fit max-w-full">
				{#if childProp}
					{@render childProp({ props })}
				{:else}
					<div {...props}>{@render children?.()}</div>
				{/if}
			</div>
		</div>
	{/snippet}
</TabsPrimitive.List>
