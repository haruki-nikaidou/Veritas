<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon } from '@hugeicons/core-free-icons';
	import type { RemoteFormIssue } from '$app/server';
	import * as Alert from 'ui-shadcn/alert';

	/** Why a remote form was refused, if it was: its `fields.allIssues()`. */
	let { issues }: { issues: RemoteFormIssue[] | undefined } = $props();
</script>

{#if issues?.length}
	<Alert.Root variant="destructive">
		<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
		<Alert.Description>
			{#each issues as issue, index (index)}
				<p>{issue.message}</p>
			{/each}
		</Alert.Description>
	</Alert.Root>
{/if}
