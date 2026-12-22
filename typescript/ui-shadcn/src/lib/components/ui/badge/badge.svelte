<script lang="ts" module>
	import { type VariantProps, tv } from "tailwind-variants";

	export const badgeVariants = tv({
		base: "chip chip--md justify-center gap-1 overflow-hidden px-2.5 whitespace-nowrap transition-colors outline-none has-data-[icon=inline-end]:pe-2 has-data-[icon=inline-start]:ps-2 focus-visible:status-focused aria-invalid:status-invalid-field [&>svg]:pointer-events-none [&>svg]:size-3!",
		variants: {
			variant: {
				default: "chip--primary chip--accent [a]:hover:bg-accent-hover",
				secondary: "chip--secondary chip--default [a]:hover:bg-default-hover",
				destructive: "chip--danger chip--soft [a]:hover:bg-danger-soft-hover",
				outline: "chip--tertiary chip--default border border-border py-px [a]:hover:bg-default",
				ghost: "chip--tertiary chip--default hover:bg-default",
				link: "chip--tertiary text-link decoration-[1.5px] underline-offset-4 hover:underline hover:decoration-muted/50",
			},
		},
		defaultVariants: {
			variant: "default",
		},
	});

	export type BadgeVariant = VariantProps<typeof badgeVariants>["variant"];
</script>

<script lang="ts">
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAnchorAttributes } from "svelte/elements";

	let {
		ref = $bindable(null),
		href,
		class: className,
		variant = "default",
		children,
		...restProps
	}: WithElementRef<HTMLAnchorAttributes> & {
		variant?: BadgeVariant;
	} = $props();
</script>

<svelte:element
	this={href ? "a" : "span"}
	bind:this={ref}
	data-slot="badge"
	{href}
	class={cn(badgeVariants({ variant }), className)}
	{...restProps}
>
	{@render children?.()}
</svelte:element>
