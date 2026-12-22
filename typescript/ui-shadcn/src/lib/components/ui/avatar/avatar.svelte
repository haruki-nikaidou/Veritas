<script lang="ts">
	import { Avatar as AvatarPrimitive } from "bits-ui";
	import { cn } from "#lib/utils.js";

	const sizeClass = {
		default: "avatar--sm",
		sm: "avatar--sm size-6 [--avatar-size:1.5rem] [--avatar-radius:calc(var(--radius)*1.5)]",
		lg: "avatar--md",
	};

	let {
		ref = $bindable(null),
		loadingStatus = $bindable("loading"),
		size = "default",
		class: className,
		...restProps
	}: AvatarPrimitive.RootProps & {
		size?: "default" | "sm" | "lg";
	} = $props();
</script>

<AvatarPrimitive.Root
	bind:ref
	bind:loadingStatus
	data-slot="avatar"
	data-size={size}
	class={cn(
		"group/avatar avatar select-none has-data-[slot=avatar-badge]:overflow-visible",
		sizeClass[size],
		className
	)}
	{...restProps}
/>
