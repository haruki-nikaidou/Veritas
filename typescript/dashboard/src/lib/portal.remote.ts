import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { PortalServiceDefinition } from 'app-protobuf/connection/api/portal';
import { attempt, required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';

/** The applications the signed-in member may open, and the ones it consented to. */

function portal() {
	const { locals } = getRequestEvent();
	if (locals.member === null) error(401, 'Not signed in');
	return locals.grpc.api(PortalServiceDefinition);
}

/** The applications the member may open; no icons, as the CSP blocks external images. */
export const launchableApplications = query(async () => {
	const { applications } = await required(portal().listLaunchableApplications({}));
	return applications.map(({ id, name, launchUrl }) => ({ id, name, launchUrl: launchUrl ?? null }));
});

/** The applications the member consented to, with the scopes it granted. */
export const consents = query(async () => {
	const { consents } = await required(portal().listConsents({}));
	return consents.map(({ applicationId, applicationName, scopes, grantedAt }) => ({
		applicationId,
		applicationName,
		scopes,
		grantedAt: grantedAt ?? null
	}));
});

/** Withdraw the member's consent to an application, `revokeConsent.for(applicationId)`. */
export const revokeConsent = form('unchecked', async (data: { id: string }) => {
	await attempt(() => portal().revokeConsent({ applicationId: field(data, 'id') }));
	return { done: 'revoked' as const };
});
