<script lang="ts">
	import { Tag } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** Whether a webhook endpoint is enabled, and whether failing deliveries disabled it. */
	let { enabled, disabledAt }: { enabled: boolean; disabledAt: Date | null } = $props();
</script>

{#if enabled}
	<Tag type="green" size="sm">{m.webhook_state_enabled()}</Tag>
{:else if disabledAt !== null}
	<Tag type="red" size="sm">{m.webhook_state_failing()}</Tag>
{:else}
	<Tag type="outline" size="sm">{m.webhook_state_disabled()}</Tag>
{/if}
