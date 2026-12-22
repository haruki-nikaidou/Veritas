<script lang="ts">
	import { Label } from "#lib/components/ui/label/index.js";
	import { cn } from "#lib/utils.js";
	import type { ComponentProps } from "svelte";

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: ComponentProps<typeof Label> = $props();
</script>

<Label
	bind:ref
	data-slot="field-label"
	class={cn(
		"group/field-label peer/field-label w-fit leading-snug has-[>[data-slot=field]]:w-full has-[>[data-slot=field]]:flex-col has-[>[data-slot=field]]:rounded-xl has-[>[data-slot=field]]:border has-[>[data-slot=field]]:has-aria-checked:border-accent has-[>[data-slot=field]]:has-aria-checked:bg-accent-soft has-[>[data-slot=field]]:not-has-[:disabled,[data-disabled],[aria-checked=true]]:hover:bg-default-soft has-[>[data-slot=field]]:has-focus-visible:ring-2 has-[>[data-slot=field]]:has-focus-visible:ring-focus *:data-[slot=field]:p-4",
		className
	)}
	{...restProps}
>
	{@render children?.()}
</Label>
