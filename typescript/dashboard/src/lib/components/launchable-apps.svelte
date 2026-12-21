<script lang="ts">
	import { Button, EmptyState, SkeletonPlaceholder, Tile } from 'carbon-components-svelte';
	import Apps from 'carbon-icons-svelte/lib/Apps.svelte';
	import Launch from 'carbon-icons-svelte/lib/Launch.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** The applications the member may open, as tiles, streaming in after the page. */
	let {
		applications
	}: { applications: Promise<{ id: string; name: string; launchUrl: string | null }[]> } = $props();
</script>

<Deferred value={applications}>
	{#snippet skeleton()}
		<div class="grid">
			{#each { length: 3 }, card (card)}
				<SkeletonPlaceholder width="100%" height="8rem" />
			{/each}
		</div>
	{/snippet}
	{#snippet children(applications)}
		{#if applications.length === 0}
			<EmptyState size="sm" titleText={m.apps_none()}>
				<svelte:fragment slot="illustration"><Apps size={32} /></svelte:fragment>
			</EmptyState>
		{:else}
			<div class="grid">
				{#each applications as application (application.id)}
					<Tile>
						<div class="card">
							<h2>{application.name}</h2>
							{#if application.launchUrl !== null}
								<Button
									href={application.launchUrl}
									target="_blank"
									rel="noopener noreferrer"
									kind="tertiary"
									size="small"
									icon={Launch}
								>
									{m.apps_open()}
								</Button>
							{/if}
						</div>
					</Tile>
				{/each}
			</div>
		{/if}
	{/snippet}
</Deferred>

<style>
	.grid {
		display: grid;
		gap: var(--cds-spacing-05);
		grid-template-columns: minmax(0, 1fr);
	}

	@media (min-width: 42rem) {
		.grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (min-width: 66rem) {
		.grid {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}

	.card {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--cds-spacing-06);
	}

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
		overflow-wrap: anywhere;
	}
</style>