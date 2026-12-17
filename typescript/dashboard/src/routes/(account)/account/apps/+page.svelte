<script lang="ts">
	import { IconShieldCheck } from '@tabler/icons-svelte';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import LaunchableApps from '#lib/components/launchable-apps.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		() => m.apps_revoked()
	);
</script>

<div class="flex flex-col gap-8">
	<h1 class="text-2xl font-semibold">{m.apps_title()}</h1>

	<section class="flex flex-col gap-4">
		<LaunchableApps applications={data.applications} />
	</section>

	<section class="flex flex-col gap-4">
		<div class="flex flex-col gap-1">
			<h2 class="text-xl font-semibold">{m.apps_consents()}</h2>
			<p class="text-sm text-muted-foreground">{m.apps_consents_hint()}</p>
		</div>
		<Deferred value={data.consents}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-2.5">
					{#each { length: 3 }, row (row)}
						<Skeleton class="h-16 w-full" />
					{/each}
				</div>
			{/snippet}
			{#snippet children(consents)}
				{#if consents.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconShieldCheck /></Empty.Media>
							<Empty.Title>{m.apps_consents_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Item.Group>
						{#each consents as consent (consent.applicationId)}
							<Item.Root variant="outline" size="sm">
								<Item.Media variant="icon"><IconShieldCheck /></Item.Media>
								<Item.Content>
									<Item.Title>{consent.applicationName}</Item.Title>
									{#if consent.grantedAt}
										<Item.Description>
											{m.apps_granted_on({ date: formatDate(consent.grantedAt) })}
										</Item.Description>
									{/if}
									<div class="flex flex-wrap gap-1">
										{#each consent.scopes as scope (scope)}
											<Badge variant="outline">{scope}</Badge>
										{/each}
									</div>
								</Item.Content>
								<Item.Actions>
									<ConfirmForm
										action="?/revoke"
										label={m.apps_revoke()}
										title={m.apps_revoke_title({ application: consent.applicationName })}
										description={m.apps_revoke_description()}
										fields={{ application_id: consent.applicationId }}
									/>
								</Item.Actions>
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}
			{/snippet}
		</Deferred>
	</section>
</div>
