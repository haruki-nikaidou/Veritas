import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import type { TransactionKind as Kind } from '#lib/books.js';
import { accountsOf, reference } from '#lib/server/books.js';
import { attempt, required } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { field } from '#lib/server/form.js';
import { transactionInputOf, type TransactionFields } from '#lib/server/forms.js';
import { transactionView, valueOf } from '#lib/server/views.js';

const PAGE_SIZE = 50;

/**
 * Transactions, newest first, filtered by `search`, the page's query:
 * `owner` (with everyone's books, `all`), `account`, `category`, `kind`,
 * `from`, `to`, `public`, and `page`, the next page's token.
 */
export const transactionList = query('unchecked', async (arg: { all: boolean; search: string }) => {
	const { all, search } = arg ?? {};
	if (typeof all !== 'boolean' || typeof search !== 'string') error(400, 'Bad request');
	const { locals } = getRequestEvent();
	const params = new URLSearchParams(search);
	const text = (name: string) => params.get(name) || undefined;
	const day = (name: string) => {
		const value = params.get(name) ?? '';
		return isDay(value) ? value : undefined;
	};
	const kind = valueOf(TransactionKind, params.get('kind') ?? '');
	const filter = {
		owner: all ? (text('owner') ?? '') : '',
		account: text('account') ?? '',
		category: text('category') ?? '',
		kind: kind === null ? '' : (params.get('kind') as Kind),
		from: day('from') ?? '',
		to: day('to') ?? '',
		public: params.get('public') === '1'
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
				page: { pageSize: PAGE_SIZE, pageToken: params.get('page') ?? '' }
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
});

const transactions = () => getRequestEvent().locals.grpc.api(TransactionServiceDefinition);

/** Book a transaction. */
export const createTransaction = form('unchecked', async (data: TransactionFields) => {
	await attempt(async () => {
		const transaction = await transactionInputOf(getRequestEvent().locals, data);
		await transactions().createTransaction({ transaction });
	});
	return { done: 'transaction_created' as const };
});

/** Change the transaction `updateTransaction.for(id)`. */
export const updateTransaction = form('unchecked', async (data: TransactionFields & { id: string }) => {
	await attempt(async () => {
		const transaction = await transactionInputOf(getRequestEvent().locals, data);
		await transactions().updateTransaction({ id: field(data, 'id'), transaction });
	});
	return { done: 'transaction_updated' as const };
});

/** Delete the transaction `deleteTransaction.for(id)`. */
export const deleteTransaction = form('unchecked', async (data: { id: string }) => {
	await attempt(() => transactions().deleteTransaction({ id: field(data, 'id') }));
	return { done: 'transaction_deleted' as const };
});
