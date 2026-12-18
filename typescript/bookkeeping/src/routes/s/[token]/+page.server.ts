import { error } from '@sveltejs/kit';
import { ShareServiceDefinition } from 'app-protobuf/bookkeeping/api/share';
import { ClientError, Status } from 'grpc-client';
import { m } from '#lib/paraglide/messages.js';
import { reference } from '#lib/server/books.js';
import { required } from '#lib/server/calls.js';
import { accountView, transactionView } from '#lib/server/views.js';
import type { PageServerLoad } from './$types';

/**
 * What a share link shows, read-only: an account with its transactions
 * (`page`: the next page's token), or one transaction with its account's
 * name. An unknown, revoked or expired link is not found.
 */
export const load: PageServerLoad = async ({ locals, params, url }) => {
	const shares = locals.grpc.api(ShareServiceDefinition);
	const token = params.token;
	const shared = await shares.openShareLink({ token }).catch((e: unknown) => {
		if (e instanceof ClientError && e.code === Status.NOT_FOUND) error(404, m.share_not_found());
		throw e;
	});
	const books = await reference(locals);
	if (shared.account !== undefined) {
		const list = await required(
			shares.listSharedTransactions({ token, page: { pageSize: 50, pageToken: url.searchParams.get('page') ?? '' } })
		);
		return {
			account: accountView(shared.account),
			transaction: null,
			accountName: shared.account.name,
			transactions: list.transactions.map(transactionView),
			next: list.nextPageToken || null,
			...books
		};
	}
	if (shared.transaction?.transaction === undefined) error(404, m.share_not_found());
	return {
		account: null,
		transaction: transactionView(shared.transaction.transaction),
		accountName: shared.transaction.accountName,
		transactions: [],
		next: null,
		...books
	};
};
