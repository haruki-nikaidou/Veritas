<script lang="ts">
	import { Slider as SliderPrimitive } from "bits-ui";
	import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";

	let {
		ref = $bindable(null),
		value = $bindable(),
		orientation = "horizontal",
		thumbLabel,
		thumbValueText,
		class: className,
		...restProps
	}: WithoutChildrenOrChild<SliderPrimitive.RootProps> & {
		/** The thumbs' accessible name. */
		thumbLabel?: string;
		/** What a thumb's value reads as, when not its number. */
		thumbValueText?: string;
	} = $props();
</script>

<!--
Discriminated Unions + Destructing (required for bindable) do not
get along, so we shut typescript up by casting `value` to `never`.
-->
<SliderPrimitive.Root
	bind:ref
	bind:value={value as never}
	data-slot="slider"
	{orientation}
	class={cn(
		"slider gap-0 select-none data-[disabled]:status-disabled data-[orientation=vertical]:min-h-40 data-[orientation=vertical]:w-auto",
		className
	)}
	{...restProps}
>
	{#snippet children({ thumbItems })}
		<span data-slot="slider-track" data-orientation={orientation} class="slider__track border-0">
			<!-- Clips the range to the track's corners without cutting the thumbs' focus ring. -->
			<span class="absolute inset-0 overflow-hidden rounded-[inherit]">
				<SliderPrimitive.Range data-slot="slider-range" class="slider__fill" />
			</span>
			{#each thumbItems as thumb (thumb.index)}
				<SliderPrimitive.Thumb
					data-slot="slider-thumb"
					index={thumb.index}
					aria-label={thumbLabel}
					aria-valuetext={thumbValueText}
					class="slider__thumb data-[orientation=horizontal]:top-0 data-[orientation=vertical]:left-0 focus-visible:z-10 focus-visible:status-focused data-[active]:cursor-grabbing data-[active]:after:scale-90 motion-reduce:data-[active]:after:scale-100"
				/>
			{/each}
		</span>
	{/snippet}
</SliderPrimitive.Root>
