<script lang="ts" module>
	import { tv, type VariantProps } from "tailwind-variants";
	export const inputGroupAddonVariants = tv({
		base: "flex cursor-text gap-2 text-sm font-medium select-none [&>svg:not([class*='size-'])]:size-4",
		variants: {
			align: {
				"inline-start": "input-group__prefix order-first has-[>button]:ps-1.5 group-has-[>textarea]/input-group:items-start group-has-[>textarea]/input-group:pt-2",
				"inline-end": "input-group__suffix order-last has-[>button]:pe-1.5 group-has-[>textarea]/input-group:items-start group-has-[>textarea]/input-group:pt-2",
				"block-start": "order-first w-full items-center justify-start px-3 pt-3 text-field-placeholder [.border-b]:pb-3",
				"block-end": "order-last w-full items-center justify-start px-3 pb-3 text-field-placeholder [.border-t]:pt-3",
			},
		},
		defaultVariants: {
			align: "inline-start",
		},
	});

	export type InputGroupAddonAlign = VariantProps<typeof inputGroupAddonVariants>["align"];
</script>

<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		class: className,
		children,
		align = "inline-start",
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> & {
		align?: InputGroupAddonAlign;
	} = $props();
</script>

<div
	bind:this={ref}
	role="group"
	data-slot="input-group-addon"
	data-align={align}
	class={cn(inputGroupAddonVariants({ align }), className)}
	onclick={(e) => {
		if ((e.target as HTMLElement).closest("button")) {
			return;
		}
		e.currentTarget.parentElement?.querySelector("input")?.focus();
	}}
	{...restProps}
>
	{@render children?.()}
</div>
