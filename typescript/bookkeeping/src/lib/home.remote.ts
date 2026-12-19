import { getRequestEvent, query } from '$app/server';
import { RecurringServiceDefinition } from 'app-protobuf/bookkeeping/api/recurring';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import { accountsOf, payoutsOf, reference } from '#lib/server/books.js';
import { required } from '#lib/server/calls.js';
import { addDays, today } from '#lib/server/dates.js';
import { recurringView, transactionView } from '#lib/server/views.js';

/**
 * The member's own books at a glance: bills due within 30 days (overdue
 * ones and others' public ones included), the payouts of the member's
 * investments due in the same days, the accounts in use and the latest
 * transactions. `archived` holds the archived accounts, which the latest
 * transactions may still name: a closed investment's is one.
 * Always the member's own, whatever the switch says.
 */
export const overview = query(async () => {
	const { locals } = getRequestEvent();
	const until = addDays(today(), 30);
	const [{ payments }, payouts, accounts, { transactions }, books] = await Promise.all([
		required(locals.grpc.api(RecurringServiceDefinition).listUpcomingPayments({ until })),
		payoutsOf(locals, {}),
		accountsOf(locals, { includeArchived: true }),
		required(locals.grpc.api(TransactionServiceDefinition).listTransactions({ page: { pageSize: 10, pageToken: '' } })),
		reference(locals)
	]);
	return {
		payments: payments.map(recurringView),
		payouts: payouts.filter((i) => i.payoutOn !== null && i.payoutOn <= until),
		accounts: accounts.filter((a) => !a.archived),
		archived: accounts.filter((a) => a.archived),
		transactions: transactions.map(transactionView),
		...books
	};
});
