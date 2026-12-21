<script lang="ts">
	import { IconAlertCircle } from '@tabler/icons-svelte';
	import type { RemoteFormIssue } from '$app/server';
	import * as Alert from '#lib/components/ui/alert/index.js';

	/** Why a remote form was refused, if it was: its `fields.allIssues()`. */
	let { issues }: { issues: RemoteFormIssue[] | undefined } = $props();
</script>

{#if issues?.length}
	<Alert.Root variant="destructive">
		<IconAlertCircle />
		<Alert.Description>
			{#each issues as issue, index (index)}
				<p>{issue.message}</p>
			{/each}
		</Alert.Description>
	</Alert.Root>
{/if}
