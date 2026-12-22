<script lang="ts">
	import { Switch as SwitchPrimitive } from "bits-ui";
	import { heroState } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		checked = $bindable(false),
		size = "default",
		...restProps
	}: WithoutChildrenOrChild<SwitchPrimitive.RootProps> & {
		size?: "sm" | "default";
	} = $props();
</script>

<SwitchPrimitive.Root
	bind:ref
	bind:checked
	data-slot="switch"
	data-size={size}
	class={cn(
		"switch group/switch peer relative h-fit max-w-fit shrink-0 outline-none after:absolute after:-inset-x-3 after:-inset-y-2",
		size === "sm" ? "switch--sm" : "switch--md",
		className
	)}
	{...restProps}
>
	{#snippet child({ props })}
		<button {...heroState(props)}>
			<span
				class="switch__control group-aria-invalid/switch:outline-1 group-aria-invalid/switch:outline-solid group-aria-invalid/switch:outline-danger group-has-focus-visible/field-label:ring-0 group-has-focus-visible/field-label:ring-offset-0"
			>
				<SwitchPrimitive.Thumb data-slot="switch-thumb" class="switch__thumb pointer-events-none" />
			</span>
		</button>
	{/snippet}
</SwitchPrimitive.Root>
