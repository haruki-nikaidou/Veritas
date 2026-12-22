<script lang="ts">
	import * as Collapsible from "#lib/components/ui/collapsible/index.js";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { cn, type WithoutChild } from "#lib/utils.js";
	import TraceIcon from "./trace-icon.svelte";
	import type { Collapsible as CollapsiblePrimitive } from "bits-ui";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithoutChild<CollapsiblePrimitive.TriggerProps> = $props();
</script>

<Collapsible.Trigger
	bind:ref
	data-slot="trace-collapsible-trigger"
	class={cn(
		"gap-1 rounded-lg focus-visible:status-focused group/trace-collapsible-trigger flex w-fit max-w-full min-w-0 cursor-pointer items-center text-left text-muted transition-colors outline-none hover:text-foreground has-[[data-status=error]]:text-danger",
		className
	)}
	{...restProps}
>
	{@render children?.()}
	<TraceIcon class="transition-transform group-aria-expanded/trace-collapsible-trigger:rotate-90">
		<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2}  />
	</TraceIcon>
</Collapsible.Trigger>
