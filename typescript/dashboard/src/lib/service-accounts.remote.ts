import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import {
	ServiceAccountSecretServiceDefinition,
	type IssuedServiceAccountSecret
} from 'app-protobuf/auth/api/service_account_secret';
import { ServiceAccountServiceDefinition, ServiceAccountState } from 'app-protobuf/membership/api/service_account';
import { allowed, attempt, BAD_WINDOW, dateOf, PAGE_SIZE, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';

/**
 * Service accounts, for the admin console's service account pages, and the
 * secrets they sign in with. ServiceAccountService and
 * ServiceAccountSecretService check every call.
 */

/** A service account's state, by the name the service account pages use. */
type ServiceAccountStateName = 'active' | 'suspended' | 'deleted';

const STATES: Partial<Record<ServiceAccountState, ServiceAccountStateName>> = {
	[ServiceAccountState.ACTIVE]: 'active',
	[ServiceAccountState.SUSPENDED]: 'suspended',
	[ServiceAccountState.DELETED]: 'deleted'
};

/** The state a page's `state` parameter names. */
function accountStateOf(name: string): ServiceAccountState | undefined {
	const entry = Object.entries(STATES).find(([, value]) => value === name);
	return entry === undefined ? undefined : (Number(entry[0]) as ServiceAccountState);
}

/** The overlaps a rotation offers, in seconds: none, an hour, a day. */
const OVERLAPS = [0, 3600, 86400];

const accounts = () => getRequestEvent().locals.grpc.api(ServiceAccountServiceDefinition);
const secrets = () => getRequestEvent().locals.grpc.api(ServiceAccountSecretServiceDefinition);

/**
 * A page (`pageToken`, the URL's `page`) of the service accounts matching
 * `query` (a username prefix or part of a display name), in the state
 * `state` (any when empty).
 */
export const serviceAccountList = query(
	'unchecked',
	async (arg: { query: string; state: string; pageToken: string }) => {
		const { query, state, pageToken } = arg ?? {};
		if (typeof query !== 'string' || typeof state !== 'string' || typeof pageToken !== 'string') {
			error(400, 'Bad request');
		}
		const listed = await required(
			accounts().listServiceAccounts({
				query,
				state: accountStateOf(state),
				page: { pageSize: PAGE_SIZE, pageToken }
			})
		);
		return {
			accounts: listed.serviceAccounts.map((account) => ({
				id: account.id,
				name: account.displayName || account.username,
				username: account.username,
				state: STATES[account.state] ?? null,
				createdAt: account.createdAt ?? null
			})),
			nextPage: listed.nextPageToken || null
		};
	}
);

/** The service account `serviceAccountId`. */
export const serviceAccount = query('unchecked', async (serviceAccountId: string) => {
	if (typeof serviceAccountId !== 'string') error(400, 'Bad request');
	const account = await required(accounts().getServiceAccount({ serviceAccountId }));
	return {
		id: account.id,
		name: account.displayName || account.username,
		username: account.username,
		displayName: account.displayName,
		state: STATES[account.state] ?? null,
		createdAt: account.createdAt ?? null,
		deletedAt: account.deletedAt ?? null
	};
});

/** The secrets of the service account `serviceAccountId`; `null` when the caller may not read them. */
export const serviceAccountSecrets = query('unchecked', async (serviceAccountId: string) => {
	if (typeof serviceAccountId !== 'string') error(400, 'Bad request');
	const listed = await allowed(secrets().listServiceAccountSecrets({ serviceAccountId }));
	return (
		listed?.secrets.map(({ id, name, createdAt, expiresAt, lastUsedAt }) => ({
			id,
			name,
			createdAt: createdAt ?? null,
			expiresAt: expiresAt ?? null,
			lastUsedAt: lastUsedAt ?? null
		})) ?? null
	);
});

/** Create a service account, then show it. */
export const createServiceAccount = form('unchecked', async (data: { username: string; display_name: string }) => {
	const created = await attempt(() =>
		accounts().createServiceAccount({
			username: field(data, 'username').trim(),
			displayName: field(data, 'display_name').trim()
		})
	);
	redirect(303, `/admin/service-accounts/${created.id}`);
});

/** Rename the service account `renameServiceAccount.for(serviceAccountId)`. */
export const renameServiceAccount = form('unchecked', async (data: { id: string; display_name: string }) => {
	const displayName = field(data, 'display_name').trim();
	await attempt(() =>
		accounts().updateServiceAccount({
			serviceAccountId: field(data, 'id'),
			displayName
		})
	);
	return { done: 'renamed' as const };
});

/** Change the username of the service account `changeServiceAccountUsername.for(serviceAccountId)`. */
export const changeServiceAccountUsername = form('unchecked', async (data: { id: string; username: string }) => {
	const username = field(data, 'username').trim();
	await attempt(() =>
		accounts().changeServiceAccountUsername({
			serviceAccountId: field(data, 'id'),
			username
		})
	);
	return { done: 'username' as const };
});

/** Suspend the service account `suspendServiceAccount.for(serviceAccountId)`. */
export const suspendServiceAccount = form('unchecked', async (data: { id: string }) => {
	await attempt(() => accounts().suspendServiceAccount({ serviceAccountId: field(data, 'id') }));
	return { done: 'suspended' as const };
});

/** Reinstate the service account `reinstateServiceAccount.for(serviceAccountId)`. */
export const reinstateServiceAccount = form('unchecked', async (data: { id: string }) => {
	await attempt(() =>
		accounts().reinstateServiceAccount({
			serviceAccountId: field(data, 'id')
		})
	);
	return { done: 'reinstated' as const };
});

/** Delete the service account `deleteServiceAccount.for(serviceAccountId)`. */
export const deleteServiceAccount = form('unchecked', async (data: { id: string }) => {
	await attempt(() => accounts().deleteServiceAccount({ serviceAccountId: field(data, 'id') }));
	return { done: 'deleted' as const };
});

/** Restore the deleted service account `restoreServiceAccount.for(serviceAccountId)`. */
export const restoreServiceAccount = form('unchecked', async (data: { id: string }) => {
	await attempt(() => accounts().restoreServiceAccount({ serviceAccountId: field(data, 'id') }));
	return { done: 'restored' as const };
});

/** A new secret as the page shows it, once. */
function issued({ secret, value }: IssuedServiceAccountSecret) {
	return { issued: { name: secret?.name ?? '', value } };
}

/**
 * A new secret of the service account `createServiceAccountSecret.for(serviceAccountId)`
 * named `name`, expiring at `expires_at` (UTC; empty never expires).
 */
export const createServiceAccountSecret = form(
	'unchecked',
	async (data: { id: string; name: string; expires_at: string }) => {
		const expiresAt = dateOf(data, 'expires_at');
		if (expiresAt === null) return BAD_WINDOW();
		return issued(
			await attempt(() =>
				secrets().createServiceAccountSecret({
					serviceAccountId: field(data, 'id'),
					name: field(data, 'name').trim(),
					expiresAt
				})
			)
		);
	}
);

/**
 * Replace the secret `rotateServiceAccountSecret.for(secretId)` of the
 * service account `service_account_id` with a new one; the old one keeps
 * working for `overlap` seconds.
 */
export const rotateServiceAccountSecret = form(
	'unchecked',
	async (data: { id: string; service_account_id: string; overlap: string; expires_at: string }) => {
		const expiresAt = dateOf(data, 'expires_at');
		if (expiresAt === null) return BAD_WINDOW();
		const overlapSeconds = Number(field(data, 'overlap'));
		if (!OVERLAPS.includes(overlapSeconds)) refuse({ error: 'invalid' });
		return issued(
			await attempt(() =>
				secrets().rotateServiceAccountSecret({
					serviceAccountId: field(data, 'service_account_id'),
					secretId: field(data, 'id'),
					overlapSeconds,
					expiresAt
				})
			)
		);
	}
);

/** Revoke the secret `revokeServiceAccountSecret.for(secretId)` of the service account `service_account_id`. */
export const revokeServiceAccountSecret = form(
	'unchecked',
	async (data: { id: string; service_account_id: string }) => {
		await attempt(() =>
			secrets().revokeServiceAccountSecret({
				serviceAccountId: field(data, 'service_account_id'),
				secretId: field(data, 'id')
			})
		);
		return { done: 'revoked' as const };
	}
);
