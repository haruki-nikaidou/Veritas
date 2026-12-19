import { isActionFailure, redirect } from '@sveltejs/kit';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { InvestmentServiceDefinition } from 'app-protobuf/bookkeeping/api/investment';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import { accountsOf, institutionsOf, reference } from '#lib/server/books.js';
import { attempt, field, required } from '#lib/server/calls.js';
import { revokeShareAction, shareAction, updateAccount } from '#lib/server/forms.js';
import {
	cancelNoticeAction,
	giveNoticeAction,
	recordPayoutAction,
	updateInvestmentAction
} from '#lib/server/investments.js';
import { accountView, investmentView, transactionView } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * An account within reach, its transactions (`page`: the next page's
 * token), its owner's other accounts and institutions, and its terms when
 * it is an investment.
 */
export const load: PageServerLoad = async ({ locals, parent, params, url }) => {
	const { can } = await parent();
	const account = accountView(await required(locals.grpc.api(AccountServiceDefinition).getAccount({ id: params.id })));
	const [list, accounts, institutions, { investment }, books] = await Promise.all([
		required(
			locals.grpc.api(TransactionServiceDefinition).listTransactions({
				all: can.control,
				accountId: account.id,
				kind: TransactionKind.UNSPECIFIED,
				page: { pageSize: 50, pageToken: url.searchParams.get('page') ?? '' }
			})
		),
		accountsOf(locals, { all: can.control, includeArchived: true }),
		institutionsOf(locals, can.control),
		required(locals.grpc.api(InvestmentServiceDefinition).getInvestment({ accountId: account.id })),
		reference(locals)
	]);
	return {
		account,
		investment: investment === undefined ? null : investmentView(investment),
		transactions: list.transactions.map(transactionView),
		next: list.nextPageToken || null,
		accounts: accounts.filter((a) => a.ownerId === account.ownerId),
		institutions: institutions.filter((i) => i.ownerId === account.ownerId),
		...books
	};
};

export const actions = {
	update: async ({ locals, request }) => updateAccount(locals, await request.formData()),

	/** Archive the account (`archived=true`) or bring it back. */
	archive: async ({ locals, request }) => {
		const data = await request.formData();
		return updateAccount(locals, data, field(data, 'archived') === 'true');
	},

	/** Delete the account and go back to the list. */
	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		const result = await attempt(() => locals.grpc.api(AccountServiceDefinition).deleteAccount({ id }));
		if (isActionFailure(result)) return result;
		redirect(303, '/accounts');
	},

	share: shareAction,
	revokeShare: revokeShareAction,

	updateInvestment: updateInvestmentAction,
	recordPayout: recordPayoutAction,
	giveNotice: giveNoticeAction,
	cancelNotice: cancelNoticeAction
} satisfies Actions;
