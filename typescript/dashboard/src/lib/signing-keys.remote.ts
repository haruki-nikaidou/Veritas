import { form, getRequestEvent, query } from '$app/server';
import { SamlCertificateServiceDefinition, SamlCertificateState } from 'app-protobuf/connection/api/saml_certificate';
import { SigningKeyServiceDefinition, SigningKeyState } from 'app-protobuf/connection/api/signing_key';
import { attempt, required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';

/**
 * The keys that sign ID and access tokens and the certificates that sign
 * SAML assertions, for the admin console's signing keys page.
 * SigningKeyService and SamlCertificateService check every call.
 */

const STATES: Partial<Record<SigningKeyState, 'pending' | 'active' | 'retiring' | 'retired'>> = {
	[SigningKeyState.PENDING]: 'pending',
	[SigningKeyState.ACTIVE]: 'active',
	[SigningKeyState.RETIRING]: 'retiring',
	[SigningKeyState.RETIRED]: 'retired'
};

const SAML_STATES: Partial<Record<SamlCertificateState, 'pending' | 'active' | 'retired'>> = {
	[SamlCertificateState.PENDING]: 'pending',
	[SamlCertificateState.ACTIVE]: 'active',
	[SamlCertificateState.RETIRED]: 'retired'
};

const keys = () => getRequestEvent().locals.grpc.api(SigningKeyServiceDefinition);
const certificates = () => getRequestEvent().locals.grpc.api(SamlCertificateServiceDefinition);

/** Every key that signs ID and access tokens, newest first. */
export const signingKeys = query(async () => {
	const listed = await required(keys().listSigningKeys({}));
	return listed.keys.map((key) => ({
		id: key.id,
		state: STATES[key.state] ?? null,
		createdAt: key.createdAt ?? null,
		activatedAt: key.activatedAt ?? null,
		activatesAt: key.activatesAt ?? null,
		retireAt: key.retireAt ?? null,
		retiredAt: key.retiredAt ?? null
	}));
});

/** Every certificate that signs SAML assertions, newest first. */
export const samlCertificates = query(async () => {
	const listed = await required(certificates().listSamlCertificates({}));
	return listed.certificates.map((certificate) => ({
		id: certificate.id,
		state: SAML_STATES[certificate.state] ?? null,
		fingerprint: certificate.sha256Fingerprint,
		pem: certificate.certificatePem,
		notAfter: certificate.notAfter ?? null,
		createdAt: certificate.createdAt ?? null,
		activatedAt: certificate.activatedAt ?? null,
		retiredAt: certificate.retiredAt ?? null
	}));
});

/** Create a pending key, unless there is one already. */
export const rotateSigningKey = form('unchecked', async (_: Record<string, never>) => {
	await attempt(() => keys().rotateSigningKey({}));
	return { done: 'rotated' as const };
});

/** Publish a pending SAML certificate, unless there is one already. */
export const startSamlCertificateRotation = form('unchecked', async (_: Record<string, never>) => {
	await attempt(() => certificates().startSamlCertificateRotation({}));
	return { done: 'saml_started' as const };
});

/** Make the pending SAML certificate `activateSamlCertificate.for(id)` sign, retiring the active one. */
export const activateSamlCertificate = form('unchecked', async (data: { id: string }) => {
	await attempt(() => certificates().activateSamlCertificate({ id: field(data, 'id') }));
	return { done: 'saml_activated' as const };
});

/** Delete the pending SAML certificate `cancelSamlCertificateRotation.for(id)`. */
export const cancelSamlCertificateRotation = form('unchecked', async (data: { id: string }) => {
	await attempt(() => certificates().cancelSamlCertificateRotation({ id: field(data, 'id') }));
	return { done: 'saml_cancelled' as const };
});
