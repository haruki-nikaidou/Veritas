<script lang="ts">
	import { Checkbox as CheckboxPrimitive } from "bits-ui";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { MinusSignIcon } from '@hugeicons/core-free-icons';
	import { Tick02Icon } from '@hugeicons/core-free-icons';
	import { heroState } from "#lib/hero.js";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		checked = $bindable(false),
		indeterminate = $bindable(false),
		class: className,
		...restProps
	}: WithoutChildrenOrChild<CheckboxPrimitive.RootProps> = $props();
</script>

<CheckboxPrimitive.Root
	bind:ref
	data-slot="checkbox"
	class={cn(
		"checkbox peer relative h-fit max-w-fit shrink-0 after:absolute after:-inset-x-3 after:-inset-y-2",
		className
	)}
	bind:checked
	bind:indeterminate
	{...restProps}
>
	{#snippet child({ props, checked, indeterminate })}
		<button {...heroState(props)}>
			<span
				class="checkbox__control group-has-focus-visible/field-label:ring-0 group-has-focus-visible/field-label:ring-offset-0"
			>
				<span data-slot="checkbox-indicator" class="checkbox__indicator" aria-hidden="true">
					{#if indeterminate}
						<HugeiconsIcon icon={MinusSignIcon} strokeWidth={3} />
					{:else if checked}
						<HugeiconsIcon icon={Tick02Icon} strokeWidth={3} />
					{/if}
				</span>
			</span>
		</button>
	{/snippet}
</CheckboxPrimitive.Root>
