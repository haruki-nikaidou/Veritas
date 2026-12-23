<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { DataTable, EmptyState, Link, Stack, Text } from 'carbon-components-svelte';
	import Debug from 'carbon-icons-svelte/lib/Debug.svelte';
	import { formatDate } from '#lib/admin.js';
	import { bugReports } from '#lib/ai-bug-reports.remote.js';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<PageTitle parts={[m.ai_nav_bug_reports(), m.admin_ai_agent()]} />

<Stack gap={6}>
	<Stack gap={2}>
		<Text tag="h2" type="heading-03">{m.ai_nav_bug_reports()}</Text>
		<Text color="secondary">{m.ai_bug_reports_description()}</Text>
	</Stack>

	<Deferred value={bugReports(page.url.searchParams.get('page') ?? '')}>
		{#snippet children({ reports, nextPage })}
			{#if reports.length === 0}
				<EmptyState size="sm" titleText={m.ai_bug_reports_none()}>
					<svelte:fragment slot="illustration"><Debug size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					size="short"
					headers={[
						{ key: 'title', value: m.ai_bug_report_title() },
						{ key: 'createdAt', value: m.ai_bug_report_filed() }
					]}
					rows={reports}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'title'}
							<span class="report">
								<Link href={resolve('/(admin)/admin/ai-agent/bug-reports/[id]', { id: row.id })}>{row.title}</Link>
							</span>
						{:else if cell.key === 'createdAt'}
							<span class="when">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
			<Pager next={nextPage} />
		{/snippet}
	</Deferred>
</Stack>

<style>
	/* A long title breaks instead of widening the table past a phone's width. */
	.report {
		overflow-wrap: anywhere;
	}

	.when {
		color: var(--cds-text-secondary);
	}
</style>
