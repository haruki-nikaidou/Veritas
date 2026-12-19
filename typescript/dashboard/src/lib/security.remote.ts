import { command, form, getRequestEvent, query } from '$app/server';
import { redirect, type RequestEvent } from '@sveltejs/kit';
import { PasskeyServiceDefinition } from 'app-protobuf/auth/api/passkey';
import { PasswordServiceDefinition } from 'app-protobuf/auth/api/password';
import { TotpServiceDefinition } from 'app-protobuf/auth/api/totp';
import { UpstreamIdentityServiceDefinition } from 'app-protobuf/auth/api/upstream_identity';
import { UpstreamSignInServiceDefinition } from 'app-protobuf/auth/edge/upstream';
import { ClientError, Status } from 'grpc-client';
import { renderSVG } from 'uqr';
import { attempt, lastMethod, refused, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';
import { passkeyStep, setUpstreamBinding, signInProviders, textArg } from '#lib/server/sign-in.js';
import { guarded } from '#lib/server/step-up.js';
import { deviceOf } from '#lib/user-agent.js';

/**
 * The member's ways to sign in, on the account's security page: passkeys,
 * password, second factors and linked accounts. A change that needs a
 * recent authentication sends the member to prove it first (`guarded`).
 */

/** Where an upstream provider sends the browser back after linking, with `?upstream=<outcome>`. */
const SECURITY_PAGE = '/account/security';

const passkeyService = () => getRequestEvent().locals.grpc.api(PasskeyServiceDefinition);
const totpService = () => getRequestEvent().locals.grpc.api(TotpServiceDefinition);

/**
 * A command's request as the security page's: a step-up the command
 * begins comes back to the page, not to the command's endpoint.
 */
function pageEvent(): RequestEvent {
	const event = getRequestEvent();
	return { ...event, url: new URL(SECURITY_PAGE, event.url) };
}

/** The member's password and second factors, and the upstream providers it may link. */
export const securityOverview = query(async () => {
	const event = getRequestEvent();
	const [password, factors, providers] = await Promise.all([
		event.locals.grpc.api(PasswordServiceDefinition).getPassword({}),
		event.locals.grpc.api(TotpServiceDefinition).getSecondFactors({}),
		signInProviders(event)
	]);
	return {
		passwordChangedAt: password.changedAt ?? null,
		totp: factors.totpEnrolledAt
			? { enrolledAt: factors.totpEnrolledAt, lastUsedAt: factors.totpLastUsedAt ?? null }
			: null,
		recoveryCodesLeft: factors.recoveryCodesLeft,
		providers
	};
});

/** The member's passkeys. */
export const passkeys = query(async () => {
	const { passkeys } = await required(passkeyService().listPasskeys({}));
	return passkeys.map(({ id, name, createdAt, lastUsedAt, backedUp }) => ({
		id,
		name,
		createdAt: createdAt ?? null,
		lastUsedAt: lastUsedAt ?? null,
		synced: backedUp
	}));
});

/** The upstream accounts linked to the member. */
export const upstreamIdentities = query(async () => {
	const { identities } = await required(
		getRequestEvent().locals.grpc.api(UpstreamIdentityServiceDefinition).listUpstreamIdentities({})
	);
	return identities.map(({ id, providerId, providerDisplayName, label, createdAt, lastUsedAt }) => ({
		id,
		providerId,
		providerName: providerDisplayName,
		label: label ?? null,
		createdAt: createdAt ?? null,
		lastUsedAt: lastUsedAt ?? null
	}));
});

/** Refuse a value app-server didn't accept, with its rule (the password's length) when it gave one. */
function invalidValue(e: unknown): never {
	if (e instanceof ClientError && e.code === Status.INVALID_ARGUMENT) {
		refuse({ error: 'invalid', detail: e.details || undefined });
	}
	refused(e);
}

/** A wrong code is the member's typo, not a conflict. */
function wrongCode(e: unknown): never {
	if (e instanceof ClientError && e.code === Status.INVALID_ARGUMENT) refuse({ error: 'invalid' });
	refused(e);
}

/** Begin registering a passkey: the options for `navigator.credentials.create()`. */
export const passkeyRegistrationOptions = command(() => {
	const event = pageEvent();
	return passkeyStep(() =>
		guarded(event, async () => {
			const { options } = await passkeyService().startPasskeyRegistration({});
			return { options };
		})
	);
});

/** Finish registering it with the browser's credential, named after the device it was made on. */
export const addPasskey = command('unchecked', (credential: string) => {
	const event = pageEvent();
	return passkeyStep(async () => {
		const created = textArg(credential);
		if (created === '') refuse({ error: 'passkey_failed' });
		const name = deviceOf(event.request.headers.get('user-agent') ?? undefined);
		return guarded(event, async () => {
			await passkeyService().finishPasskeyRegistration({ name, credential: created });
			return { done: 'passkey_added' as const };
		});
	});
});

/** Rename the passkey `renamePasskey.for(passkeyId)`. */
export const renamePasskey = form('unchecked', async (data: { id: string; name: string }) => {
	const passkeyId = field(data, 'id');
	const name = field(data, 'name').trim();
	return attempt(async () => {
		await passkeyService().renamePasskey({ passkeyId, name });
		return { done: 'passkey_renamed' as const };
	});
});

/** Remove the passkey `deletePasskey.for(passkeyId)`, unless it is the member's last way to sign in. */
export const deletePasskey = form('unchecked', async (data: { id: string }) => {
	const passkeyId = field(data, 'id');
	return guarded(
		getRequestEvent(),
		async () => {
			await passkeyService().deletePasskey({ passkeyId });
			return { done: 'passkey_removed' as const };
		},
		lastMethod
	);
});

/**
 * Set the member's password; the other sessions end. The fields start with
 * `_`, so a refused form never sends them back.
 */
export const setPassword = form('unchecked', async (data: { _password: string; _confirm: string }) => {
	const event = getRequestEvent();
	const password = field(data, '_password');
	if (password !== field(data, '_confirm')) refuse({ error: 'passwords_differ' });
	return guarded(
		event,
		async () => {
			const { sessionsEnded } = await event.locals.grpc.api(PasswordServiceDefinition).setPassword({ password });
			return { done: 'password_set' as const, sessionsEnded };
		},
		invalidValue
	);
});

/** Begin enrolling an authenticator: its secret, as a URI and a QR code. */
export const startTotp = form(async () =>
	guarded(getRequestEvent(), async () => {
		const { uri, secret } = await totpService().startTotpEnrolment({});
		// Inline SVG: the CSP blocks `data:` images.
		return { totp: { uri, secret, qr: renderSVG(uri) } };
	})
);

/** Confirm the authenticator with a code it shows; the recovery codes, shown once. */
export const confirmTotp = form('unchecked', async (data: { code: string }) => {
	const code = field(data, 'code').replace(/\s/g, '');
	return guarded(
		getRequestEvent(),
		async () => {
			const { recoveryCodes } = await totpService().confirmTotpEnrolment({ code });
			return { recoveryCodes };
		},
		wrongCode
	);
});

/** Remove the authenticator. */
export const deleteTotp = form('unchecked', async (_: Record<string, never>) =>
	guarded(getRequestEvent(), async () => {
		await totpService().deleteTotp({});
		return { done: 'totp_removed' as const };
	})
);

/** Replace the recovery codes; the new ones, shown once. */
export const regenerateRecoveryCodes = form('unchecked', async (_: Record<string, never>) =>
	guarded(getRequestEvent(), async () => {
		const { recoveryCodes } = await totpService().regenerateRecoveryCodes({});
		return { recoveryCodes };
	})
);

/** Send the browser to the chosen upstream provider, to link its account. */
export const linkUpstream = form('unchecked', async (data: { provider: string }) => {
	const event = getRequestEvent();
	const providerId = field(data, 'provider');
	if (providerId === '') refuse({ error: 'invalid' });
	const authorization = await guarded(event, () =>
		event.locals.grpc
			.edge(UpstreamSignInServiceDefinition)
			.beginUpstreamLink({ providerId, returnTo: SECURITY_PAGE })
	);
	setUpstreamBinding(event.cookies, authorization.binding);
	// The provider's authorization endpoint, as app-server built it.
	redirect(303, authorization.url, { external: true });
});

/** Unlink the upstream account `unlinkUpstream.for(identityId)`, unless it is the member's last way to sign in. */
export const unlinkUpstream = form('unchecked', async (data: { id: string }) => {
	const identityId = field(data, 'id');
	return guarded(
		getRequestEvent(),
		async () => {
			await getRequestEvent().locals.grpc.api(UpstreamIdentityServiceDefinition).unlinkUpstreamIdentity({ identityId });
			return { done: 'upstream_unlinked' as const };
		},
		lastMethod
	);
});
