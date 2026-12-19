/** Form parsing and form actions of investments, which several pages share. */
import type { ActionFailure } from '@sveltejs/kit';
import { InvestmentKind, InvestmentServiceDefinition, type InvestmentTerms } from 'app-protobuf/bookkeeping/api/investment';
import type { FormError } from '#lib/form-error.js';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { attempt, field, invalid } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { valueOf } from '#lib/server/views.js';

type FormEvent = { locals: App.Locals; request: Request };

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

/**
 * The terms a form describes for an investment of `kind`: `rate`,
 * `opened_on`, `matures_on` and `auto_record` (term deposit, bond),
 * `min_hold_days` and `notice_days` (notice deposit), `payout_account`,
 * `category`.
 */
export function termsOf(data: FormData, kind: InvestmentKind): InvestmentTerms | ActionFailure<FormError> {
	const notice = kind === InvestmentKind.NOTICE_DEPOSIT;
	const rate = field(data, 'rate').trim();
	const openedOn = field(data, 'opened_on');
	const maturesOn = field(data, 'matures_on');
	const payoutAccountId = field(data, 'payout_account');
	const autoRecord = !notice && field(data, 'auto_record') === 'true';
	if (!isDay(openedOn)) return invalid();
	if (!RATE.test(rate) || Number(rate) > 100) return invalid(m.error_interest_rate());
	if (!notice && (!isDay(maturesOn) || maturesOn <= openedOn)) return invalid(m.error_matures_on());
	const minHoldDays = notice ? daysOf(field(data, 'min_hold_days')) : 0;
	const noticeDays = notice ? daysOf(field(data, 'notice_days')) : 0;
	if (minHoldDays === null || noticeDays === null) return invalid(m.error_days());
	if (autoRecord && payoutAccountId === '') return invalid(m.error_auto_needs_payout());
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

/** Replace the terms of the investment `id`, whose kind is `kind`. */
export async function updateInvestmentAction({ locals, request }: FormEvent) {
	const data = await request.formData();
	const kind = valueOf(InvestmentKind, field(data, 'kind'));
	if (kind === null) return invalid();
	const terms = termsOf(data, kind);
	if ('status' in terms) return terms;
	return attempt(async () => {
		await locals.grpc.api(InvestmentServiceDefinition).updateInvestment({ accountId: field(data, 'id'), terms });
		return { done: 'investment_updated' as const };
	});
}

/**
 * Record the payout of the investment `id` due on `payout_on`: `interest`
 * (in `currency`, the investment's; empty: the estimate) on `occurred_on`,
 * paid to `payout_account`.
 */
export async function recordPayoutAction({ locals, request }: FormEvent) {
	const data = await request.formData();
	const payoutOn = field(data, 'payout_on');
	const occurredOn = field(data, 'occurred_on');
	const payoutAccountId = field(data, 'payout_account');
	if (!isDay(payoutOn) || !isDay(occurredOn)) return invalid();
	if (payoutAccountId === '') return invalid(m.error_payout_account());
	return attempt(async () => {
		const entered = field(data, 'interest').trim();
		const interest =
			entered === '' ? undefined : parseAmount(entered, exponentIn(await currencies(locals), field(data, 'currency')), true);
		if (interest === null || (interest !== undefined && interest < 0)) return invalid(m.error_amount());
		await locals.grpc.api(InvestmentServiceDefinition).recordPayout({
			accountId: field(data, 'id'),
			payoutOn,
			interest: interest === undefined ? undefined : BigInt(interest),
			occurredOn,
			payoutAccountId
		});
		return { done: 'payout_recorded' as const };
	});
}

/**
 * Give notice on the notice deposit `id` on `notice_on`: a withdrawal of
 * `amount` (in `currency`, the deposit's), or of everything when it is empty.
 */
export async function giveNoticeAction({ locals, request }: FormEvent) {
	const data = await request.formData();
	const noticeOn = field(data, 'notice_on');
	if (!isDay(noticeOn)) return invalid();
	return attempt(async () => {
		const entered = field(data, 'amount').trim();
		const amount =
			entered === '' ? undefined : parseAmount(entered, exponentIn(await currencies(locals), field(data, 'currency')));
		if (amount === null) return invalid(m.error_amount());
		await locals.grpc.api(InvestmentServiceDefinition).giveNotice({
			accountId: field(data, 'id'),
			noticeOn,
			amount: amount === undefined ? undefined : BigInt(amount)
		});
		return { done: 'notice_given' as const };
	});
}

/** Withdraw the pending notice of the notice deposit `id`. */
export async function cancelNoticeAction({ locals, request }: FormEvent) {
	const accountId = field(await request.formData(), 'id');
	return attempt(async () => {
		await locals.grpc.api(InvestmentServiceDefinition).cancelNotice({ accountId });
		return { done: 'notice_cancelled' as const };
	});
}
