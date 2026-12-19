import { accountsOf, payoutsOf, reference } from '#lib/server/books.js';
import { cancelNoticeAction, recordPayoutAction } from '#lib/server/investments.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The payouts coming: the maturities of the member's term deposits and
 * bonds and the withdrawals of their notice deposits, or with everyone's
 * books everyone's; and the accounts a payout may go to.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { all } = await parent();
	const [investments, accounts, { currencies }] = await Promise.all([
		payoutsOf(locals, { all }),
		accountsOf(locals, { all }),
		reference(locals)
	]);
	return { investments, accounts, currencies };
};

export const actions = {
	recordPayout: recordPayoutAction,
	cancelNotice: cancelNoticeAction
} satisfies Actions;
