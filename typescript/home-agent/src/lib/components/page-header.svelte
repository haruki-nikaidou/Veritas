<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Separator } from '#lib/components/ui/separator/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';

	/** A page's top bar: the sidebar's toggle, then `children`. */
	let { children }: { children: Snippet } = $props();
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
	<Sidebar.Trigger class="-ms-1" />
	<Separator orientation="vertical" class="me-1 data-[orientation=vertical]:h-4" />
	{@render children()}
</header>
