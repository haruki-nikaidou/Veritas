<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		Breadcrumb,
		BreadcrumbItem,
		Button,
		ComposedModal,
		DataTable,
		EmptyState,
		Heading,
		InlineNotification,
		ModalBody,
		ModalHeader,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow,
		Tag,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import History from 'carbon-icons-svelte/lib/History.svelte';
	import Renew from 'carbon-icons-svelte/lib/Renew.svelte';
	import Send from 'carbon-icons-svelte/lib/Send.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import WebhookFormFields from '#lib/components/webhook-form-fields.svelte';
	import WebhookStateBadge from '#lib/components/webhook-state-badge.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import {
		deleteWebhookEndpoint,
		rotateWebhookSecret,
		testWebhook,
		updateWebhookEndpoint,
		webhookDeliveries,
		webhookEndpoint,
		webhookEventTypes
	} from '#lib/webhooks.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	type Delivery = Awaited<ReturnType<typeof webhookDeliveries>>['deliveries'][number];

	const id = $derived(page.params.id ?? '');
	const [endpoint, eventTypes] = $derived(await Promise.all([webhookEndpoint(id), webhookEventTypes()]));
	const mayWrite = $derived(can(data.abilities, 'connection.webhooks.write'));
	// Instances of the endpoint's forms, dropped when the page is left: a new
	// secret and a test's outcome stay on the page until then.
	const update = $derived(updateWebhookEndpoint.for(id));
	const rotate = $derived(rotateWebhookSecret.for(id));
	const test = $derived(testWebhook.for(id));
	const rotated = $derived(rotate.result?.rotated ?? null);
	const tested = $derived(test.result?.tested ?? null);
	// Read by a block inside `{#if tested}`, which can re-run once `tested` is null again.
	const testError = $derived(tested?.error ?? null);
	/** The delivery whose details are open, if any: one modal for the whole table. */
	let viewing = $state<Delivery | null>(null);

	toastForm(
		() => update,
		() => m.webhook_saved()
	);
	toastForm(
		() => test,
		() => null
	);

	function statusLabel(status: Delivery['status']): string {
		switch (status) {
			case 'pending':
				return m.webhook_delivery_pending();
			case 'delivered':
				return m.webhook_delivery_delivered();
			case 'failed':
				return m.webhook_delivery_failed();
			case null:
				return m.webhook_delivery_unknown();
		}
	}

	/** How the receiver answered a delivery's last attempt. */
	function responseText(delivery: Delivery): string {
		if (delivery.responseStatus === null) {
			return delivery.lastAttemptAt === null ? '—' : m.webhook_no_response();
		}
		const status = `HTTP ${delivery.responseStatus}`;
		return delivery.durationMs === null ? status : `${status} · ${m.webhook_duration({ ms: delivery.durationMs })}`;
	}
</script>

<PageTitle parts={[endpoint.url, m.admin_webhooks()]} />

{#snippet status(delivery: Delivery)}
	<Tag
		type={delivery.status === 'delivered' ? 'green' : delivery.status === 'failed' ? 'red' : 'outline'}
		size="sm"
	>
		{statusLabel(delivery.status)}
	</Tag>
{/snippet}

<Stack gap={6}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/webhooks')}>{m.admin_webhooks()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props} class="crumb">{endpoint.url}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<div class="title">
		<Stack gap={2}>
			<div class="heading">
				<Heading type="heading-04">{endpoint.url}</Heading>
				<WebhookStateBadge enabled={endpoint.enabled} disabledAt={endpoint.disabledAt} />
			</div>
			{#if endpoint.createdAt}
				<p class="secondary">{m.webhook_created_on({ date: formatDate(endpoint.createdAt) })}</p>
			{/if}
		</Stack>
		{#if mayWrite}
			<div class="actions">
				<form {...test.enhance(keepValues)}>
					<Button type="submit" kind="tertiary" size="small" icon={Send} disabled={test.pending > 0}>
						{m.webhook_test()}
					</Button>
				</form>
				<ConfirmForm
					form={rotate}
					label={m.webhook_rotate()}
					title={m.webhook_rotate_title()}
					description={m.webhook_rotate_description()}
					kind="tertiary"
					icon={Renew}
				/>
				<ConfirmForm
					form={deleteWebhookEndpoint.for(id)}
					label={m.webhook_delete()}
					title={m.webhook_delete_title()}
					description={m.webhook_delete_description()}
					icon={TrashCan}
				/>
			</div>
		{/if}
	</div>

	{#if !endpoint.enabled && endpoint.disabledAt !== null}
		<InlineNotification
			kind="error"
			lowContrast
			hideCloseButton
			title={m.webhook_failing_title({ date: formatDate(endpoint.disabledAt) })}
			subtitle={m.webhook_failing_description()}
		/>
	{/if}

	{#if rotated !== null}
		<InlineNotification
			kind="success"
			lowContrast
			hideCloseButton
			title={m.webhook_rotated()}
			subtitle={m.webhook_secret_once()}
		>
			<div class="copy-row">
				<div class="grow">
					<TextInput value={rotated.secret} readonly labelText={m.webhook_secret()} hideLabel />
				</div>
				<CopyButton value={rotated.secret} />
			</div>
		</InlineNotification>
	{/if}

	{#if tested !== null}
		<InlineNotification
			kind={tested.status === 'delivered' ? 'success' : 'error'}
			lowContrast
			hideCloseButton
			title={tested.status === 'delivered' ? m.webhook_test_delivered() : m.webhook_test_failed()}
			subtitle={responseText(tested)}
		>
			{#if testError}
				<code class="error">{testError}</code>
			{/if}
		</InlineNotification>
	{/if}

	<Tile>
		<Stack gap={6}>
			<h2 class="section">{m.webhook_settings()}</h2>
			<form {...update.enhance(keepValues)}>
				<Stack gap={6}>
					<WebhookFormFields id="endpoint" fields={update.fields} {eventTypes} {endpoint} disabled={!mayWrite} />
					{#if mayWrite}
						<div>
							<Button type="submit">{m.save()}</Button>
						</div>
					{/if}
				</Stack>
			</form>
		</Stack>
	</Tile>

	<section>
		<Stack gap={5}>
			<Stack gap={2}>
				<h2 class="section">{m.webhook_deliveries()}</h2>
				<p class="secondary">{m.webhook_deliveries_hint()}</p>
			</Stack>
			<Deferred value={webhookDeliveries({ endpointId: id, pageToken: page.url.searchParams.get('page') ?? '' })}>
				{#snippet children({ deliveries, nextPage })}
					{#if deliveries.length === 0}
						<EmptyState titleText={m.webhook_deliveries_none()} size="sm">
							<svelte:fragment slot="illustration"><History size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<DataTable
							size="short"
							headers={[
								{ key: 'eventType', value: m.webhook_delivery_event() },
								{ key: 'status', value: m.webhook_delivery_status() },
								{ key: 'attempts', value: m.webhook_delivery_attempts() },
								{ key: 'responseStatus', value: m.webhook_delivery_response() },
								{ key: 'lastAttemptAt', value: m.webhook_delivery_last_attempt() },
								{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
							]}
							rows={deliveries.map((delivery) => ({ ...delivery, id: delivery.eventId }))}
						>
							<svelte:fragment slot="cell" let:row let:cell>
								{#if cell.key === 'eventType'}
									<div class="lines">
										<code>{row.eventType}</code>
										<span class="secondary small">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
									</div>
								{:else if cell.key === 'status'}
									<div class="lines">
										<div>{@render status(row)}</div>
										{#if row.nextAttemptAt}
											<span class="secondary small">
												{m.webhook_delivery_next({ date: formatDate(row.nextAttemptAt) })}
											</span>
										{/if}
									</div>
								{:else if cell.key === 'attempts'}
									{row.attempts}
								{:else if cell.key === 'responseStatus'}
									<div class="lines response">
										<span>{responseText(row)}</span>
										{#if row.error}
											<span class="secondary small truncate" title={row.error}>{row.error}</span>
										{/if}
									</div>
								{:else if cell.key === 'lastAttemptAt'}
									<span class="secondary">{row.lastAttemptAt ? formatDate(row.lastAttemptAt) : '—'}</span>
								{:else if cell.key === 'actions'}
									<Button kind="tertiary" size="small" onclick={() => (viewing = row)}>
										{m.webhook_delivery_view()}
									</Button>
								{/if}
							</svelte:fragment>
						</DataTable>
					{/if}
					<Pager next={nextPage} />
				{/snippet}
			</Deferred>
		</Stack>
	</section>
</Stack>

<ComposedModal size="lg" bind:open={() => viewing !== null, (open) => (viewing = open ? viewing : null)}>
	{#if viewing !== null}
		<ModalHeader title={viewing.eventType} iconDescription={m.dialog_close()} />
		<ModalBody>
			<Stack gap={5}>
				<p>{m.webhook_delivery_view_description()}</p>
				<StructuredList condensed flush>
					<StructuredListBody>
						<StructuredListRow>
							<StructuredListCell noWrap>{m.webhook_delivery_event_id()}</StructuredListCell>
							<StructuredListCell><code class="break">{viewing.eventId}</code></StructuredListCell>
						</StructuredListRow>
						<StructuredListRow>
							<StructuredListCell noWrap>{m.webhook_delivery_status()}</StructuredListCell>
							<StructuredListCell>{@render status(viewing)}</StructuredListCell>
						</StructuredListRow>
						<StructuredListRow>
							<StructuredListCell noWrap>{m.webhook_delivery_response()}</StructuredListCell>
							<StructuredListCell>{responseText(viewing)}</StructuredListCell>
						</StructuredListRow>
						{#if viewing.error}
							<StructuredListRow>
								<StructuredListCell noWrap>{m.webhook_delivery_error()}</StructuredListCell>
								<StructuredListCell><span class="break">{viewing.error}</span></StructuredListCell>
							</StructuredListRow>
						{/if}
					</StructuredListBody>
				</StructuredList>
				<pre class="payload">{viewing.payload}</pre>
				<div><CopyButton value={viewing.payload} /></div>
			</Stack>
		</ModalBody>
	{/if}
</ComposedModal>

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-04);
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}

	.crumb {
		display: inline-block;
		max-width: 28rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		vertical-align: bottom;
	}

	.section {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	.small {
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}

	.copy-row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		width: 100%;
		margin-block: var(--cds-spacing-03);
	}

	.grow {
		flex: 1;
		min-width: 0;
	}

	.lines {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	.response {
		max-width: 20rem;
	}

	.truncate {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.error {
		display: block;
		width: 100%;
		overflow-wrap: anywhere;
	}

	.break {
		overflow-wrap: anywhere;
	}

	.payload {
		max-height: 20rem;
		overflow: auto;
		padding: var(--cds-spacing-05);
		background: var(--cds-layer-02);
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		line-height: var(--cds-code-01-line-height);
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
</style>
