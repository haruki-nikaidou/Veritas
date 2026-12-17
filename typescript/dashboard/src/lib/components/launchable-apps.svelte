<script lang="ts">
	import { IconApps, IconExternalLink } from '@tabler/icons-svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The applications the member may open, as cards, streaming in after the page. */
	let {
		applications
	}: { applications: Promise<{ id: string; name: string; launchUrl: string | null }[]> } = $props();
</script>

<Deferred value={applications}>
	{#snippet skeleton()}
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each { length: 3 }, card (card)}
				<Skeleton class="h-32 w-full" />
			{/each}
		</div>
	{/snippet}
	{#snippet children(applications)}
		{#if applications.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><IconApps /></Empty.Media>
					<Empty.Title>{m.apps_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each applications as application (application.id)}
					<Card.Root>
						<Card.Header>
							<Card.Title><h2>{application.name}</h2></Card.Title>
						</Card.Header>
						{#if application.launchUrl !== null}
							<Card.Footer>
								<Button href={application.launchUrl} target="_blank" rel="noopener noreferrer" variant="outline">
									{m.apps_open()}
									<IconExternalLink data-icon="inline-end" />
								</Button>
							</Card.Footer>
						{/if}
					</Card.Root>
				{/each}
			</div>
		{/if}
	{/snippet}
</Deferred>
