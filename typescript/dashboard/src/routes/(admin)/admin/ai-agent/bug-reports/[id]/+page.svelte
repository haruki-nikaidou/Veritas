<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Breadcrumb, BreadcrumbItem, Stack, Text, Tile } from 'carbon-components-svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import { bugReport, deleteBugReport } from '#lib/ai-bug-reports.remote.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const id = $derived(page.params.id ?? '');
	const report = $derived(await bugReport(id));
</script>

<PageTitle parts={[report.title, m.ai_nav_bug_reports()]} />

<Stack gap={6}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/ai-agent/bug-reports')}>{m.ai_nav_bug_reports()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props} class="crumb">{report.title}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<div class="title">
		<div class="heading">
			<Stack gap={2}>
				<Text tag="h2" type="heading-03" wrap="break-word">{report.title}</Text>
				{#if report.createdAt}
					<Text type="body-compact-01" color="secondary">
						{m.ai_bug_report_filed_on({ date: formatDate(report.createdAt) })}
					</Text>
				{/if}
			</Stack>
		</div>
		<div class="actions">
			<CopyButton value={report.body} label={m.ai_bug_report_copy()} />
			{#if can(data.abilities, 'ai_agent.manage')}
				<ConfirmForm
					form={deleteBugReport.for(id)}
					label={m.ai_bug_report_delete()}
					title={m.ai_bug_report_delete_title()}
					description={m.ai_bug_report_delete_description()}
					icon={TrashCan}
					iconOnly
				/>
			{/if}
		</div>
	</div>

	<Tile>
		<!-- Sanitized by `markdownHtml` on the server. -->
		<div class="markdown">{@html report.bodyHtml}</div>
	</Tile>
</Stack>

<style>
	.actions {
		display: flex;
		gap: var(--cds-spacing-03);
	}

	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.heading {
		flex: 1 1 16rem;
		min-width: 0;
	}

	.crumb {
		display: inline-block;
		max-width: 28rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		vertical-align: bottom;
	}

	/* Carbon resets every element: the report's Markdown gets its look back here. */
	.markdown {
		font-size: var(--cds-body-01-font-size);
		line-height: var(--cds-body-01-line-height);
		overflow-wrap: anywhere;

		:global {
			> * + * {
				margin-block-start: var(--cds-spacing-05);
			}

			:is(h1, h2, h3, h4, h5, h6) {
				font-size: var(--cds-heading-02-font-size);
				font-weight: var(--cds-heading-02-font-weight);
				line-height: var(--cds-heading-02-line-height);
			}

			:is(p, li, td, th) {
				font-size: inherit;
				line-height: inherit;
			}

			strong {
				font-weight: 600;
			}

			em {
				font-style: italic;
			}

			a[href] {
				color: var(--cds-link-primary);
				text-decoration: underline;
			}

			:is(ul, ol) {
				padding-inline-start: var(--cds-spacing-06);
			}

			ul {
				list-style: disc;
			}

			ol {
				list-style: decimal;
			}

			blockquote {
				padding-inline-start: var(--cds-spacing-05);
				border-inline-start: 2px solid var(--cds-border-strong-01);
				color: var(--cds-text-secondary);
			}

			code {
				font-family: var(--cds-code-01-font-family);
				font-size: var(--cds-code-01-font-size);
			}

			pre {
				overflow-x: auto;
				padding: var(--cds-spacing-05);
				background: var(--cds-layer-02);
				overflow-wrap: normal;
			}

			table {
				display: block;
				overflow-x: auto;
			}

			:is(th, td) {
				padding: var(--cds-spacing-03);
				border: 1px solid var(--cds-border-subtle-01);
				text-align: start;
			}

			hr {
				border: 0;
				border-block-start: 1px solid var(--cds-border-subtle-01);
			}
		}
	}
</style>
