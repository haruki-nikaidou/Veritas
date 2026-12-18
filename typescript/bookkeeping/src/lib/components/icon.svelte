<script lang="ts">
	import { cn } from '#lib/utils.js';

	/**
	 * A member-chosen Iconify icon (`prefix:name`), served by this app. It is
	 * a mask over the text colour, so it follows the theme.
	 */
	let { icon, class: className }: { icon: string; class?: string } = $props();

	const url = $derived(/^[a-z0-9-]+:[a-z0-9-]+$/.test(icon) ? `url('/icons/${icon.replace(':', '/')}.svg')` : null);
</script>

{#if url !== null}
	<span
		aria-hidden="true"
		class={cn('inline-block size-4 shrink-0 bg-current', className)}
		style:mask="{url} center / contain no-repeat"
		style:-webkit-mask="{url} center / contain no-repeat"
	></span>
{/if}
