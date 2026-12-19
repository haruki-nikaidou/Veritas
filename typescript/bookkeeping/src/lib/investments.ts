/** What the pages work out about investments; the server's figures decide. */
import type { AccountView, InvestmentView } from '#lib/books.js';
import { addDays } from '#lib/days.js';

/** The principal the payout on `payoutOn` pays out: the notice's amount, else everything. */
export function payoutPrincipal(investment: InvestmentView): number {
	return investment.payoutAmount ?? investment.balance;
}

/**
 * Simple interest on `principal` minor units at `rate` percent a year over
 * `days`, rounded down: the on-page estimate, never an amount that is sent.
 */
export function estimateInterest(principal: number, rate: number, days: number): number {
	return Math.floor(((principal * rate) / 100) * (days / 365));
}

/** The first day a notice deposit may be withdrawn. */
export function earliestWithdrawal(openedOn: string, minHoldDays: number): string {
	return addDays(openedOn, minHoldDays);
}

/** The withdrawal date a notice given on `noticeOn` produces. */
export function withdrawalDay(noticeOn: string, noticeDays: number, openedOn: string, minHoldDays: number): string {
	const after = addDays(noticeOn, noticeDays);
	const earliest = earliestWithdrawal(openedOn, minHoldDays);
	return after > earliest ? after : earliest;
}

/**
 * The accounts a payout may go to: the owner's, in the investment's
 * currency, never the investment's own; archived only when it is `keep`,
 * the one stored.
 */
export function payoutAccounts(
	accounts: AccountView[],
	of: { ownerId: string; currency: string; accountId?: string | undefined; keep?: string | null | undefined }
): AccountView[] {
	return accounts.filter(
		(a) =>
			a.ownerId === of.ownerId &&
			a.currency === of.currency &&
			a.id !== of.accountId &&
			(!a.archived || a.id === of.keep)
	);
}
