import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ShareServiceDefinition } from 'app-protobuf/bookkeeping/api/share';
import type { ShareLinkView } from '#lib/books.js';
import { attempt, required } from '#lib/server/calls.js';
import { badValue, field } from '#lib/server/form.js';
import { shareLinkView } from '#lib/server/views.js';

const shares = () => getRequestEvent().locals.grpc.api(ShareServiceDefinition);

/** The share links of an account or a transaction, newest first, expired ones included. */
export const shareLinks = query(
	'unchecked',
	async (target: { accountId?: string; transactionId?: string }): Promise<ShareLinkView[]> => {
		const { accountId, transactionId } = target ?? {};
		const valid = (id: unknown) => typeof id === 'string' && id !== '';
		if (valid(accountId) === valid(transactionId)) error(400, 'Bad request');
		const { links } = await required(shares().listShareLinks(valid(accountId) ? { accountId } : { transactionId }));
		return links.map(shareLinkView);
	}
);

/** How long a new share link lasts, by the form's choice; `undefined`: forever. */
const EXPIRY_DAYS: Partial<Record<string, number>> = { '1': 1, '7': 7, '30': 30 };

/**
 * Share an account (`account_id`) or a transaction (`transaction_id`);
 * `createShareLink.for(id)` with the ID of either, so that each has a form of its own.
 */
export const createShareLink = form(
	'unchecked',
	async (data: { account_id: string; transaction_id: string; expires: string }) => {
		const accountId = field(data, 'account_id');
		const transactionId = field(data, 'transaction_id');
		const expiry = field(data, 'expires');
		const days = EXPIRY_DAYS[expiry];
		if ((accountId === '') === (transactionId === '') || (days === undefined && expiry !== 'never')) badValue();
		await attempt(() =>
			shares().createShareLink({
				...(accountId === '' ? { transactionId } : { accountId }),
				expiresAt: days === undefined ? undefined : new Date(Date.now() + days * 86_400_000)
			})
		);
		return { done: 'share_created' as const };
	}
);

/** Revoke the share link `revokeShareLink.for(id)`. */
export const revokeShareLink = form('unchecked', async (data: { id: string }) => {
	await attempt(() => shares().revokeShareLink({ id: field(data, 'id') }));
	return { done: 'share_revoked' as const };
});
