import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { WebhookServiceDefinition } from 'app-protobuf/connection/api/webhook';
import { attempt, PAGE_SIZE, refusedForm, required } from '#lib/server/admin.js';
import { checked, field } from '#lib/server/form.js';
import { deliveryView, endpointForm, endpointView } from '#lib/server/webhooks.js';

/**
 * Webhook endpoints, for the admin console's webhook pages, and their
 * delivery logs. WebhookService checks every call.
 */

const webhooks = () => getRequestEvent().locals.grpc.api(WebhookServiceDefinition);

/** The event types an endpoint can subscribe to. */
export const webhookEventTypes = query(async () => {
	const { eventTypes } = await required(webhooks().listWebhookEventTypes({}));
	return eventTypes;
});

/** Every endpoint. */
export const webhookEndpoints = query(async () => {
	const { endpoints } = await required(webhooks().listWebhookEndpoints({}));
	return endpoints.map(endpointView);
});

/** The endpoint `id`. */
export const webhookEndpoint = query('unchecked', async (id: string) => {
	if (typeof id !== 'string') error(400, 'Bad request');
	return endpointView(await required(webhooks().getWebhookEndpoint({ id })));
});

/** One page (`pageToken`, the URL's `page`) of the delivery log of the endpoint `endpointId`. */
export const webhookDeliveries = query('unchecked', async (arg: { endpointId: string; pageToken: string }) => {
	const { endpointId, pageToken } = arg ?? {};
	if (typeof endpointId !== 'string' || typeof pageToken !== 'string') error(400, 'Bad request');
	const { deliveries, nextPageToken } = await required(
		webhooks().listWebhookDeliveries({
			endpointId,
			page: { pageSize: PAGE_SIZE, pageToken }
		})
	);
	return {
		deliveries: deliveries.map(deliveryView),
		nextPage: nextPageToken || null
	};
});

/** Register an enabled endpoint; its signing secret is in this result only. */
export const createWebhookEndpoint = form('unchecked', async (data: { url: string; event_types: string[] }) => {
	const endpoint = endpointForm(data);
	try {
		const { endpoint: created, secret } = await webhooks().createWebhookEndpoint(endpoint);
		return { created: { id: created?.id ?? '', url: endpoint.url, secret } };
	} catch (e) {
		refusedForm(e);
	}
});

/**
 * Replace the URL, the event types and whether the endpoint
 * `updateWebhookEndpoint.for(endpointId)` is enabled; its secret stays.
 */
export const updateWebhookEndpoint = form(
	'unchecked',
	async (data: { id: string; url: string; event_types: string[]; enabled: boolean }) => {
		try {
			await webhooks().updateWebhookEndpoint({
				id: field(data, 'id'),
				...endpointForm(data),
				enabled: checked(data, 'enabled')
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'saved' as const };
	}
);

/**
 * A fresh signing secret of the endpoint `rotateWebhookSecret.for(endpointId)`,
 * in this result only; the old one stops at once.
 */
export const rotateWebhookSecret = form('unchecked', async (data: { id: string }) => {
	const { secret } = await attempt(() => webhooks().rotateWebhookSecret({ id: field(data, 'id') }));
	return { rotated: { secret } };
});

/** One `webhook.test` delivery to the endpoint `testWebhook.for(endpointId)` now, as logged. */
export const testWebhook = form('unchecked', async (data: { id: string }) => ({
	tested: deliveryView(await attempt(() => webhooks().sendTestWebhook({ id: field(data, 'id') })))
}));

/** Delete the endpoint `deleteWebhookEndpoint.for(endpointId)` with its delivery log. */
export const deleteWebhookEndpoint = form('unchecked', async (data: { id: string }) => {
	await attempt(() => webhooks().deleteWebhookEndpoint({ id: field(data, 'id') }));
	redirect(303, '/admin/webhooks');
});
