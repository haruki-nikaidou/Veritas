<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		Button,
		DataTable,
		EmptyState,
		Heading,
		InlineNotification,
		Link,
		Stack,
		Tag,
		TextInput
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Webhook from 'carbon-icons-svelte/lib/Webhook.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import WebhookFormFields from '#lib/components/webhook-form-fields.svelte';
	import WebhookStateBadge from '#lib/components/webhook-state-badge.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createWebhookEndpoint, webhookEndpoints, webhookEventTypes } from '#lib/webhooks.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const eventTypes = $derived(await webhookEventTypes());
	// An instance of its own, dropped when the page is left: the new
	// endpoint's secret stays on the page until then, and is shown only once.
	const create = createWebhookEndpoint.for('new');
	const created = $derived(create.result?.created ?? null);
</script>

<PageTitle parts={[m.admin_webhooks(), m.nav_admin()]} />

<Stack gap={6}>
	<div class="title">
		<Stack gap={2}>
			<Heading type="heading-04">{m.admin_webhooks()}</Heading>
			<p class="secondary">{m.webhooks_description()}</p>
		</Stack>
		{#if can(data.abilities, 'connection.webhooks.write')}
			<FormDialog
				form={create}
				label={m.webhooks_create()}
				title={m.webhooks_create()}
				description={m.webhooks_create_description()}
				submit={m.webhooks_create_submit()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<WebhookFormFields id="create" fields={create.fields} {eventTypes} />
			</FormDialog>
		{/if}
	</div>

	{#if created !== null}
		<InlineNotification
			kind="success"
			lowContrast
			hideCloseButton
			title={m.webhooks_created({ url: created.url })}
			subtitle={m.webhook_secret_once()}
		>
			<div class="once">
				<div class="copy-row">
					<div class="grow">
						<TextInput value={created.secret} readonly labelText={m.webhook_secret()} hideLabel />
					</div>
					<CopyButton value={created.secret} />
				</div>
				<div>
					<Button
						href={resolve('/(admin)/admin/webhooks/[id]', { id: created.id })}
						kind="tertiary"
						size="small"
					>
						{m.webhooks_open()}
					</Button>
				</div>
			</div>
		</InlineNotification>
	{/if}

	<Deferred value={webhookEndpoints()}>
		{#snippet children(endpoints)}
			{#if endpoints.length === 0}
				<EmptyState titleText={m.webhooks_none()} size="sm">
					<svelte:fragment slot="illustration"><Webhook size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					size="short"
					headers={[
						{ key: 'url', value: m.webhook_url() },
						{ key: 'eventTypes', value: m.webhook_event_types() },
						{ key: 'enabled', value: m.webhook_state() },
						{ key: 'createdAt', value: m.created_at() }
					]}
					rows={endpoints}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'url'}
							<span class="url">
								<Link href={resolve('/(admin)/admin/webhooks/[id]', { id: row.id })}>{row.url}</Link>
							</span>
						{:else if cell.key === 'eventTypes'}
							<div class="tags">
								{#each row.eventTypes as type (type)}
									<Tag type="outline" size="sm"><code>{type}</code></Tag>
								{/each}
							</div>
						{:else if cell.key === 'enabled'}
							<WebhookStateBadge enabled={row.enabled} disabledAt={row.disabledAt} />
						{:else if cell.key === 'createdAt'}
							<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	/* The notification's text wraps by row: the secret takes a row of its own. */
	.once {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
		width: 100%;
		margin-block: var(--cds-spacing-03);
	}

	.copy-row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.grow {
		flex: 1;
		min-width: 0;
	}

	.tags {
		display: flex;
		flex-wrap: wrap;
	}

	/* Long URLs break instead of widening the table past a phone's width. */
	.url {
		overflow-wrap: anywhere;
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}
</style>
