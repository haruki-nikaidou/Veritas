<script lang="ts">
	import { InlineNotification } from 'carbon-components-svelte';
	import type { RemoteFormIssue } from '$app/server';

	/** Why a remote form was refused, if it was: its `fields.allIssues()`. */
	let { issues }: { issues: RemoteFormIssue[] | undefined } = $props();
</script>

{#if issues?.length}
	<InlineNotification kind="error" lowContrast hideCloseButton>
		<svelte:fragment slot="subtitleChildren">
			{#each issues as issue, index (index)}
				<p>{issue.message}</p>
			{/each}
		</svelte:fragment>
	</InlineNotification>
{/if}
