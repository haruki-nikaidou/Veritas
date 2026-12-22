<script lang="ts" module>
	import { type VariantProps, tv } from "tailwind-variants";
	import { cn, type WithElementRef } from "#lib/utils.js";
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from "svelte/elements";

	export const buttonVariants = tv({
		base: "button shrink-0 aria-expanded:bg-(--button-bg-pressed) aria-invalid:status-invalid-field",
		variants: {
			variant: {
				default: "button--primary",
				outline: "button--outline",
				secondary: "button--secondary",
				ghost: "button--ghost",
				destructive: "button--danger-soft",
				link: "text-link decoration-[1.5px] underline-offset-4 hover:underline hover:decoration-muted/50 active:underline active:decoration-muted",
			},
			size: {
				default: "button--md",
				xs: "button--sm h-6 gap-1 px-2.5 text-xs [&_svg:not([class*='size-'])]:size-3",
				sm: "button--sm",
				lg: "button--lg",
				icon: "button--md button--icon-only",
				"icon-xs": "button--sm button--icon-only size-6 [&_svg:not([class*='size-'])]:size-3",
				"icon-sm": "button--sm button--icon-only",
				"icon-lg": "button--lg button--icon-only",
			},
		},
		defaultVariants: {
			variant: "default",
			size: "default",
		},
	});

	export type ButtonVariant = VariantProps<typeof buttonVariants>["variant"];
	export type ButtonSize = VariantProps<typeof buttonVariants>["size"];

	export type ButtonProps = WithElementRef<HTMLButtonAttributes> &
		WithElementRef<HTMLAnchorAttributes> & {
			variant?: ButtonVariant;
			size?: ButtonSize;
		};
</script>

<script lang="ts">
	let {
		class: className,
		variant = "default",
		size = "default",
		ref = $bindable(null),
		href = undefined,
		type = "button",
		disabled,
		children,
		...restProps
	}: ButtonProps = $props();
</script>

{#if href}
	<a
		bind:this={ref}
		data-slot="button"
		class={cn(buttonVariants({ variant, size }), className)}
		href={disabled ? undefined : href}
		aria-disabled={disabled}
		role={disabled ? "link" : undefined}
		tabindex={disabled ? -1 : undefined}
		{...restProps}
	>
		{@render children?.()}
	</a>
{:else}
	<button
		bind:this={ref}
		data-slot="button"
		class={cn(buttonVariants({ variant, size }), className)}
		{type}
		{disabled}
		{...restProps}
	>
		{@render children?.()}
	</button>
{/if}
