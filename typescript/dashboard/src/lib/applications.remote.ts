import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ApplicationServiceDefinition, ClientType } from 'app-protobuf/connection/api/application';
import {
	applicationForm,
	formValues,
	protocolOf,
	sampleConfig,
	samlFormValues,
	type ApplicationFormInput
} from '#lib/applications.js';
import { attempt, refusedForm, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';

/**
 * The applications members sign in to, for the admin console's application
 * pages. ApplicationService checks every call.
 */

const applications = () => getRequestEvent().locals.grpc.api(ApplicationServiceDefinition);

/** How long the old secret keeps working after a rotation, in seconds: at once, an hour, a day, a week. */
const OVERLAPS = [0, 3600, 86400, 604800];

/**
 * Application `id`, and what its relying party or reverse proxy is
 * configured with: an OIDC client's unexpired secrets and settings (without
 * the secret), a SAML application's IdP endpoints, or a proxy application's
 * forward-auth endpoints.
 */
export const applicationDetail = query('unchecked', async (id: string) => {
	if (typeof id !== 'string') error(400, 'Bad request');
	const [application, provider] = await Promise.all([
		required(applications().getApplication({ id })),
		required(applications().getProviderInfo({}))
	]);
	const protocol = protocolOf(application);
	const oidc = application.oidc;
	const clientId = oidc?.clientId ?? application.id;
	return {
		application: {
			id: application.id,
			name: application.name,
			protocol,
			clientId,
			confidential: oidc !== undefined && oidc.clientType !== ClientType.PUBLIC,
			values: formValues(application),
			secrets: (oidc?.secrets ?? []).map(({ id, createdAt, expiresAt }) => ({
				id,
				createdAt: createdAt ?? null,
				expiresAt: expiresAt ?? null
			})),
			createdAt: application.createdAt ?? null,
			updatedAt: application.updatedAt ?? null
		},
		discoveryUrl: provider.discoveryUrl,
		forwardAuthEndpoint: provider.forwardAuthEndpoint,
		forwardAuthNginxEndpoint: provider.forwardAuthNginxEndpoint,
		samlEntityId: provider.samlEntityId,
		samlMetadataUrl: provider.samlMetadataUrl,
		samlSsoUrl: provider.samlSsoUrl,
		samlSloUrl: provider.samlSloUrl,
		sample:
			oidc === undefined
				? null
				: sampleConfig({
						issuer: provider.issuer,
						discoveryUrl: provider.discoveryUrl,
						clientId,
						clientSecret: null,
						redirectUri: oidc.redirectUris[0] ?? '',
						scopes: oidc.allowedScopes
					})
	};
});

/** The application form's values; the form is refused when they are not valid. */
function valuesOf(data: ApplicationFormInput) {
	return applicationForm(data) ?? refuse({ error: 'invalid' });
}

/**
 * Create the application. An OIDC client's first secret (confidential
 * clients only) is in this result only, with the settings for its relying
 * party; a SAML application gets this identity provider's metadata URL and
 * endpoints; a proxy application the forward-auth endpoints. The page keeps
 * it in an instance of its own (`createApplication.for(key)`), which leaves
 * with the page.
 */
export const createApplication = form('unchecked', async (data: ApplicationFormInput) => {
	const values = valuesOf(data);
	try {
		// The provider first: once created, the secret must reach the page.
		const provider = await applications().getProviderInfo({});
		const { application, clientSecret } = await applications().createApplication(values);
		const id = application?.id ?? '';
		if (values.oidc !== undefined) {
			const clientId = application?.oidc?.clientId ?? id;
			return {
				created: {
					protocol: 'oidc' as const,
					id,
					clientId,
					clientSecret: clientSecret ?? null,
					discoveryUrl: provider.discoveryUrl,
					sample: sampleConfig({
						issuer: provider.issuer,
						discoveryUrl: provider.discoveryUrl,
						clientId,
						clientSecret: clientSecret ?? null,
						redirectUri: values.oidc.redirectUris[0] ?? '',
						scopes: values.oidc.allowedScopes
					})
				}
			};
		}
		if (values.saml !== undefined) {
			return {
				created: {
					protocol: 'saml' as const,
					id,
					entityId: values.saml.entityId,
					idpEntityId: provider.samlEntityId,
					idpMetadataUrl: provider.samlMetadataUrl,
					idpSsoUrl: provider.samlSsoUrl,
					idpSloUrl: provider.samlSloUrl
				}
			};
		}
		return {
			created: {
				protocol: 'proxy' as const,
				id,
				hosts: application?.proxy?.hosts ?? values.proxy?.hosts ?? [],
				forwardAuthEndpoint: provider.forwardAuthEndpoint,
				forwardAuthNginxEndpoint: provider.forwardAuthNginxEndpoint
			}
		};
	} catch (e) {
		refusedForm(e);
	}
});

/**
 * Read SP metadata into the application form's SAML fields; nothing is
 * stored until that form is saved. Each page posts its own instance
 * (`importSamlMetadata.for(key)`), so what was read leaves with the page.
 */
export const importSamlMetadata = form('unchecked', async (data: { metadata: string }) => {
	try {
		const imported = await applications().importSamlMetadata({ xml: field(data, 'metadata') });
		return { imported: samlFormValues(imported) };
	} catch (e) {
		refusedForm(e);
	}
});

/**
 * Replace every setting of the own protocol of application
 * `updateApplication.for(id)`; the protocol and client type never change.
 */
export const updateApplication = form('unchecked', async (data: ApplicationFormInput & { id: string }) => {
	const values = valuesOf(data);
	try {
		await applications().updateApplication({
			id: field(data, 'id'),
			name: values.name,
			iconUrl: values.iconUrl,
			launchUrl: values.launchUrl,
			oidc: values.oidc,
			proxy: values.proxy,
			saml: values.saml
		});
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'saved' as const };
});

/**
 * Issue a new client secret to application `rotateClientSecret.for(id)`,
 * in this result only; the newest old one expires after `overlap_secs`.
 */
export const rotateClientSecret = form('unchecked', async (data: { id: string; overlap_secs: string }) => {
	const overlapSecs = Number(field(data, 'overlap_secs'));
	if (!OVERLAPS.includes(overlapSecs)) refuse({ error: 'invalid' });
	const { secret, clientSecret } = await attempt(() =>
		applications().rotateClientSecret({ applicationId: field(data, 'id'), overlapSecs })
	);
	return { rotated: { value: clientSecret, expiresAt: secret?.expiresAt ?? null } };
});

/** Delete application `deleteApplication.for(id)`, then go back to the list. */
export const deleteApplication = form('unchecked', async (data: { id: string }) => {
	await attempt(() => applications().deleteApplication({ id: field(data, 'id') }));
	redirect(303, '/admin/applications');
});
