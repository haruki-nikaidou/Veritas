<script lang="ts">
	import { formatDate, type WindowView } from '#lib/admin.js';
	import { m } from '#lib/paraglide/messages.js';

	/** A validity window in words. */
	let { window }: { window: WindowView | undefined } = $props();
	const from = $derived(window?.validFrom);
	const until = $derived(window?.validUntil);
</script>

<span>
	{#if from && until}
		{m.window_between({ from: formatDate(from), until: formatDate(until) })}
	{:else if from}
		{m.window_from_only({ from: formatDate(from) })}
	{:else if until}
		{m.window_until_only({ until: formatDate(until) })}
	{:else}
		{m.window_open()}
	{/if}
</span>

<style>
	span {
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
	}
</style>