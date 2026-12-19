/** Form parsing of investments' terms, which several forms share. */
import { InvestmentKind, type InvestmentTerms } from 'app-protobuf/bookkeeping/api/investment';
import { m } from '#lib/paraglide/messages.js';
import { isDay } from '#lib/server/dates.js';
import { badValue, checked, field } from '#lib/server/form.js';

/** The longest minimum holding or notice period, in days. */
const MAX_DAYS = 3660;
/** Percent a year: at most 6 decimals. */
const RATE = /^\d{1,3}(?:\.\d{1,6})?$/;

/** A form's count of days, `null` unless a whole number from 0 to {@link MAX_DAYS}; empty is 0. */
function daysOf(text: string): number | null {
	const trimmed = text.trim();
	if (!/^\d{0,4}$/.test(trimmed)) return null;
	const days = Number(trimmed);
	return days <= MAX_DAYS ? days : null;
}

/** The fields of an investment's terms (`investment-terms-fields.svelte`). */
export type TermsFields = {
	rate: string;
	opened_on: string;
	matures_on: string;
	min_hold_days: string;
	notice_days: string;
	payout_account: string;
	category: string;
	auto_record: boolean;
};

/**
 * The terms a form describes for an investment of `kind`: `rate`,
 * `opened_on`, `matures_on` and `auto_record` (term deposit, bond),
 * `min_hold_days` and `notice_days` (notice deposit), `payout_account`,
 * `category`.
 */
export function termsOf(data: TermsFields, kind: InvestmentKind): InvestmentTerms {
	const notice = kind === InvestmentKind.NOTICE_DEPOSIT;
	const rate = field(data, 'rate').trim();
	const openedOn = field(data, 'opened_on');
	const maturesOn = field(data, 'matures_on');
	const payoutAccountId = field(data, 'payout_account');
	const autoRecord = !notice && checked(data, 'auto_record');
	if (!isDay(openedOn)) badValue();
	if (!RATE.test(rate) || Number(rate) > 100) badValue(m.error_interest_rate());
	if (!notice && (!isDay(maturesOn) || maturesOn <= openedOn)) badValue(m.error_matures_on());
	const minHoldDays = notice ? daysOf(field(data, 'min_hold_days')) : 0;
	const noticeDays = notice ? daysOf(field(data, 'notice_days')) : 0;
	if (minHoldDays === null || noticeDays === null) badValue(m.error_days());
	if (autoRecord && payoutAccountId === '') badValue(m.error_auto_needs_payout());
	return {
		rate,
		openedOn,
		maturesOn: notice ? undefined : maturesOn,
		minHoldDays,
		noticeDays,
		payoutAccountId: payoutAccountId || undefined,
		categoryId: field(data, 'category') || undefined,
		autoRecord
	};
}
