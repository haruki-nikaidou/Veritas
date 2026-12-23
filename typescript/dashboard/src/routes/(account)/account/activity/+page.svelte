<script lang="ts">
	import { EmptyState, Heading, Stack, Text } from 'carbon-components-svelte';
	import RecentlyViewed from 'carbon-icons-svelte/lib/RecentlyViewed.svelte';
	import AuditTable from '#lib/components/audit-table.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.activity_title()]} />

<Stack gap={6}>
	<Stack gap={3}>
		<Heading type="heading-04">{m.activity_title()}</Heading>
		<Text color="secondary">{m.activity_hint()}</Text>
	</Stack>
	<Deferred value={data.listing}>
		{#snippet children({ records, nextPage })}
			<Stack gap={5}>
				{#if records.length === 0}
					<EmptyState size="sm" headingLevel={2} titleText={m.activity_none()}>
						<svelte:fragment slot="illustration"><RecentlyViewed size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<AuditTable {records} showSubjects={false} />
				{/if}
				<Pager next={nextPage} />
			</Stack>
		{/snippet}
	</Deferred>
</Stack>
