import { m } from '#lib/paraglide/messages.js';

/** What each form action's `done` says when it succeeds. */
const DONE: Record<string, () => string> = {
	transaction_created: m.done_transaction_created,
	transaction_updated: m.done_transaction_updated,
	transaction_deleted: m.done_transaction_deleted,
	share_created: m.done_share_created,
	share_revoked: m.done_share_revoked,
	account_created: m.done_account_created,
	account_updated: m.done_account_updated,
	account_deleted: m.done_account_deleted,
	institution_created: m.done_institution_created,
	institution_updated: m.done_institution_updated,
	institution_deleted: m.done_institution_deleted,
	investment_updated: m.done_investment_updated,
	payout_recorded: m.done_payout_recorded,
	notice_given: m.done_notice_given,
	notice_cancelled: m.done_notice_cancelled,
	payment_created: m.done_payment_created,
	payment_updated: m.done_payment_updated,
	payment_deleted: m.done_payment_deleted,
	payment_recorded: m.done_payment_recorded,
	payment_skipped: m.done_payment_skipped,
	category_created: m.done_category_created,
	category_updated: m.done_category_updated,
	category_deleted: m.done_category_deleted,
	currency_created: m.done_currency_created,
	rate_set: m.done_rate_set,
	base_set: m.done_base_set,
	currency_deleted: m.done_currency_deleted
};

/** The toast for a successful action's result. */
export function doneMessage(result: object): string | null {
	const done = 'done' in result ? result.done : undefined;
	return typeof done === 'string' ? (DONE[done]?.() ?? null) : null;
}

/** Today in the reader's time zone, `YYYY-MM-DD`. */
export function localToday(): string {
	const now = new Date();
	return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}
