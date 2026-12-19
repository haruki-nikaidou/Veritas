import { form, getRequestEvent, query } from '$app/server';
import { SignInSettingsServiceDefinition } from 'app-protobuf/auth/api/sign_in_settings';
import { UpstreamProviderKind, UpstreamProviderServiceDefinition } from 'app-protobuf/auth/api/upstream_provider';
import { ClientError, Status } from 'grpc-client';
import { allowed, refused, refusedForm, required } from '#lib/server/admin.js';
import { checked, field, optional, refuse } from '#lib/server/form.js';

/**
 * The upstream identity providers members may sign in with, for the admin
 * console's upstream page. UpstreamProviderService checks every call.
 */

type KindName = 'oidc' | 'google' | 'github' | 'discord';

const KINDS: Record<KindName, UpstreamProviderKind> = {
	oidc: UpstreamProviderKind.OIDC,
	google: UpstreamProviderKind.GOOGLE,
	github: UpstreamProviderKind.GITHUB,
	discord: UpstreamProviderKind.DISCORD
};

function kindName(kind: UpstreamProviderKind): KindName | null {
	const found = Object.entries(KINDS).find(([, value]) => value === kind);
	return found === undefined ? null : (found[0] as KindName);
}

const providers = () => getRequestEvent().locals.grpc.api(UpstreamProviderServiceDefinition);

/** The redirect URI to register with each provider; that needs `auth.settings.read`: `null` without it. */
export const upstreamRedirectUri = query(async () => {
	const settings = await allowed(
		getRequestEvent().locals.grpc.api(SignInSettingsServiceDefinition).getSignInSettings({})
	);
	return settings?.upstreamRedirectUri ?? null;
});

/** Every upstream provider. */
export const upstreamProviders = query(async () => {
	const listed = await required(providers().listUpstreamProviders({}));
	return listed.providers.map((provider) => ({
		id: provider.id,
		kind: kindName(provider.kind),
		displayName: provider.displayName,
		issuer: provider.issuer ?? null,
		clientId: provider.clientId,
		linkByVerifiedEmail: provider.linkByVerifiedEmail,
		enabled: provider.enabled,
		createdAt: provider.createdAt ?? null
	}));
});

/** The fields a provider's forms share; the secret's starts with `_`, so a refused form never sends it back. */
type ProviderData = {
	display_name: string;
	client_id: string;
	_client_secret: string;
	link_by_verified_email: boolean;
	enabled: boolean;
};

/** Add a provider; the issuer is OIDC's only. */
export const createUpstreamProvider = form(
	'unchecked',
	async (data: ProviderData & { kind: string; issuer: string }) => {
		const name = field(data, 'kind');
		if (!(name in KINDS)) refuse({ error: 'invalid' });
		const kind = KINDS[name as KindName];
		try {
			await providers().createUpstreamProvider({
				kind,
				displayName: field(data, 'display_name').trim(),
				issuer: kind === UpstreamProviderKind.OIDC ? optional(data, 'issuer') : undefined,
				clientId: field(data, 'client_id').trim(),
				clientSecret: field(data, '_client_secret'),
				linkByVerifiedEmail: checked(data, 'link_by_verified_email'),
				enabled: checked(data, 'enabled')
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'created' as const };
	}
);

/** Change the provider `updateUpstreamProvider.for(providerId)`; an empty client secret keeps the current one. */
export const updateUpstreamProvider = form('unchecked', async (data: ProviderData & { id: string }) => {
	const secret = field(data, '_client_secret');
	try {
		await providers().updateUpstreamProvider({
			id: field(data, 'id'),
			displayName: field(data, 'display_name').trim(),
			clientId: field(data, 'client_id').trim(),
			clientSecret: secret === '' ? undefined : secret,
			linkByVerifiedEmail: checked(data, 'link_by_verified_email'),
			enabled: checked(data, 'enabled')
		});
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'updated' as const };
});

/**
 * Delete the provider `deleteUpstreamProvider.for(providerId)`;
 * FAILED_PRECONDITION while an account is linked through it.
 */
export const deleteUpstreamProvider = form('unchecked', async (data: { id: string }) => {
	try {
		await providers().deleteUpstreamProvider({ id: field(data, 'id') });
	} catch (e) {
		if (e instanceof ClientError && e.code === Status.FAILED_PRECONDITION) refuse({ error: 'provider_in_use' });
		refused(e);
	}
	return { done: 'deleted' as const };
});
