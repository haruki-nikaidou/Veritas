import { error } from '@sveltejs/kit';
import { getRequestEvent, query } from '$app/server';
import { ShareServiceDefinition } from 'app-protobuf/bookkeeping/api/share';
import type { ShareLinkView } from '#lib/books.js';
import { required } from '#lib/server/calls.js';
import { shareLinkView } from '#lib/server/views.js';

/** The share links of an account or a transaction, newest first, expired ones included. */
export const shareLinks = query(
	'unchecked',
	async (target: { accountId?: string; transactionId?: string }): Promise<ShareLinkView[]> => {
		const { accountId, transactionId } = target ?? {};
		const valid = (id: unknown) => typeof id === 'string' && id !== '';
		if (valid(accountId) === valid(transactionId)) error(400, 'Bad request');
		const shares = getRequestEvent().locals.grpc.api(ShareServiceDefinition);
		const { links } = await required(
			shares.listShareLinks(valid(accountId) ? { accountId } : { transactionId })
		);
		return links.map(shareLinkView);
	}
);
