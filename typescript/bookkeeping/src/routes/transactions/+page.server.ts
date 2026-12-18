import { TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import type { TransactionKind as Kind } from '#lib/books.js';
import { accountsOf, reference } from '#lib/server/books.js';
import { attempt, field, required } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { revokeShareAction, shareAction, transactionInputOf } from '#lib/server/forms.js';
import { transactionView, valueOf } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

const PAGE_SIZE = 50;

/**
 * Transactions, newest first, filtered by the query: `owner` (with
 * everyone's books), `account`, `category`, `kind`, `from`, `to`, `public`,
 * and `page`, the next page's token.
 */
export const load: PageServerLoad = async ({ locals, parent, url }) => {
	const { all } = await parent();
	const query = url.searchParams;
	const text = (name: string) => query.get(name) || undefined;
	const day = (name: string) => {
		const value = query.get(name) ?? '';
		return isDay(value) ? value : undefined;
	};
	const kind = valueOf(TransactionKind, query.get('kind') ?? '');
	const filter = {
		owner: all ? (text('owner') ?? '') : '',
		account: text('account') ?? '',
		category: text('category') ?? '',
		kind: kind === null ? '' : (query.get('kind') as Kind),
		from: day('from') ?? '',
		to: day('to') ?? '',
		public: query.get('public') === '1'
	};
	const [list, accounts, books] = await Promise.all([
		required(
			locals.grpc.api(TransactionServiceDefinition).listTransactions({
				all,
				ownerId: filter.owner || undefined,
				accountId: filter.account || undefined,
				categoryId: filter.category || undefined,
				kind: kind ?? TransactionKind.UNSPECIFIED,
				from: filter.from || undefined,
				to: filter.to || undefined,
				publicOnly: filter.public,
				page: { pageSize: PAGE_SIZE, pageToken: query.get('page') ?? '' }
			})
		),
		accountsOf(locals, { all, includeArchived: true }),
		reference(locals)
	]);
	return {
		transactions: list.transactions.map(transactionView),
		next: list.nextPageToken || null,
		accounts,
		filter,
		...books
	};
};

export const actions = {
	create: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			const transaction = await transactionInputOf(locals, data);
			if ('status' in transaction) return transaction;
			await locals.grpc.api(TransactionServiceDefinition).createTransaction({ transaction });
			return { done: 'transaction_created' as const };
		});
	},

	update: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			const transaction = await transactionInputOf(locals, data);
			if ('status' in transaction) return transaction;
			await locals.grpc
				.api(TransactionServiceDefinition)
				.updateTransaction({ id: field(data, 'id'), transaction });
			return { done: 'transaction_updated' as const };
		});
	},

	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(TransactionServiceDefinition).deleteTransaction({ id });
			return { done: 'transaction_deleted' as const };
		});
	},

	share: shareAction,
	revokeShare: revokeShareAction
} satisfies Actions;
