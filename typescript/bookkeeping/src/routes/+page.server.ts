import { RecurringServiceDefinition } from 'app-protobuf/bookkeeping/api/recurring';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import { accountsOf, reference } from '#lib/server/books.js';
import { required } from '#lib/server/calls.js';
import { addDays, today } from '#lib/server/dates.js';
import { recurringView, transactionView } from '#lib/server/views.js';
import type { PageServerLoad } from './$types';

/**
 * The member's own books at a glance: bills due within 30 days (overdue
 * ones and others' public ones included), accounts and the latest
 * transactions. Always the member's own, whatever the switch says.
 */
export const load: PageServerLoad = async ({ locals }) => {
	const [{ payments }, accounts, { transactions }, books] = await Promise.all([
		required(locals.grpc.api(RecurringServiceDefinition).listUpcomingPayments({ until: addDays(today(), 30) })),
		accountsOf(locals, {}),
		required(locals.grpc.api(TransactionServiceDefinition).listTransactions({ page: { pageSize: 10, pageToken: '' } })),
		reference(locals)
	]);
	return {
		payments: payments.map(recurringView),
		accounts,
		transactions: transactions.map(transactionView),
		...books
	};
};
