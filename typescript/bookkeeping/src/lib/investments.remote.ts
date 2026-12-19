import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { InvestmentKind, InvestmentServiceDefinition } from 'app-protobuf/bookkeeping/api/investment';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { accountsOf, institutionsOf, payoutsOf, reference } from '#lib/server/books.js';
import { attempt } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { badValue, field } from '#lib/server/form.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { termsOf, type TermsFields } from '#lib/server/investments.js';
import { valueOf } from '#lib/server/views.js';

const investments = () => getRequestEvent().locals.grpc.api(InvestmentServiceDefinition);

/**
 * The payouts coming: the maturities of the member's term deposits and
 * bonds and the withdrawals of their notice deposits, or with everyone's
 * books (`all`) everyone's; and the accounts a payout may go to.
 */
export const payoutList = query('unchecked', async (arg: { all: boolean }) => {
	const all = arg?.all;
	if (typeof all !== 'boolean') error(400, 'Bad request');
	const { locals } = getRequestEvent();
	const [payouts, accounts, { currencies }] = await Promise.all([
		payoutsOf(locals, { all }),
		accountsOf(locals, { all }),
		reference(locals)
	]);
	return { investments: payouts, accounts, currencies };
});

/**
 * What a new investment is made of: the member's own accounts in use and
 * institutions, whatever the switch says, since an investment is its
 * funding account's owner's, else the member's.
 */
export const investmentChoices = query(async () => {
	const { locals } = getRequestEvent();
	const [accounts, institutions, books] = await Promise.all([
		accountsOf(locals, {}),
		institutionsOf(locals, false),
		reference(locals)
	]);
	return { accounts, institutions, ...books };
});

/**
 * Open the investment and go to its account. The principal is in the
 * funding account's currency (`funding_account`), else in `currency`.
 */
export const createInvestment = form(
	'unchecked',
	async (
		data: TermsFields & {
			kind: string;
			name: string;
			funding_account: string;
			institution: string;
			principal: string;
			currency: string;
			note: string;
		}
	) => {
		const kind = valueOf(InvestmentKind, field(data, 'kind'));
		const name = field(data, 'name').trim();
		const fundingAccountId = field(data, 'funding_account');
		if (kind === null || name === '') badValue();
		const terms = termsOf(data, kind);
		const { accountId } = await attempt(async () => {
			const { locals } = getRequestEvent();
			const [funding, known] = await Promise.all([
				fundingAccountId === '' ? null : locals.grpc.api(AccountServiceDefinition).getAccount({ id: fundingAccountId }),
				currencies(locals)
			]);
			const currency = funding?.currency ?? field(data, 'currency');
			if (currency === '') badValue();
			const principal = parseAmount(field(data, 'principal'), exponentIn(known, currency));
			if (principal === null) badValue(m.error_amount());
			return investments().createInvestment({
				name,
				institutionId: field(data, 'institution') || undefined,
				kind,
				currency,
				principal: BigInt(principal),
				fundingAccountId: fundingAccountId || undefined,
				terms,
				note: field(data, 'note')
			});
		});
		redirect(303, `/accounts/${accountId}`);
	}
);

/** Replace the terms of the investment `updateInvestment.for(accountId)`, whose kind is `kind`. */
export const updateInvestment = form('unchecked', async (data: TermsFields & { id: string; kind: string }) => {
	const kind = valueOf(InvestmentKind, field(data, 'kind'));
	if (kind === null) badValue();
	const terms = termsOf(data, kind);
	await attempt(() => investments().updateInvestment({ accountId: field(data, 'id'), terms }));
	return { done: 'investment_updated' as const };
});

/**
 * Record the payout of the investment `recordPayout.for(accountId)` due on
 * `payout_on`: `interest` (in `currency`, the investment's; empty: the
 * estimate) on `occurred_on`, paid to `payout_account`.
 */
export const recordPayout = form(
	'unchecked',
	async (data: {
		id: string;
		payout_on: string;
		currency: string;
		interest: string;
		occurred_on: string;
		payout_account: string;
	}) => {
		const payoutOn = field(data, 'payout_on');
		const occurredOn = field(data, 'occurred_on');
		const payoutAccountId = field(data, 'payout_account');
		if (!isDay(payoutOn) || !isDay(occurredOn)) badValue();
		if (payoutAccountId === '') badValue(m.error_payout_account());
		await attempt(async () => {
			const entered = field(data, 'interest').trim();
			const interest =
				entered === ''
					? undefined
					: parseAmount(entered, exponentIn(await currencies(getRequestEvent().locals), field(data, 'currency')), true);
			if (interest === null || (interest !== undefined && interest < 0)) badValue(m.error_amount());
			await investments().recordPayout({
				accountId: field(data, 'id'),
				payoutOn,
				interest: interest === undefined ? undefined : BigInt(interest),
				occurredOn,
				payoutAccountId
			});
		});
		return { done: 'payout_recorded' as const };
	}
);

/**
 * Give notice on the notice deposit `giveNotice.for(accountId)` on
 * `notice_on`: a withdrawal of `amount` (in `currency`, the deposit's), or
 * of everything when it is empty.
 */
export const giveNotice = form(
	'unchecked',
	async (data: { id: string; currency: string; notice_on: string; amount: string }) => {
		const noticeOn = field(data, 'notice_on');
		if (!isDay(noticeOn)) badValue();
		await attempt(async () => {
			const entered = field(data, 'amount').trim();
			const amount =
				entered === ''
					? undefined
					: parseAmount(entered, exponentIn(await currencies(getRequestEvent().locals), field(data, 'currency')));
			if (amount === null) badValue(m.error_amount());
			await investments().giveNotice({
				accountId: field(data, 'id'),
				noticeOn,
				amount: amount === undefined ? undefined : BigInt(amount)
			});
		});
		return { done: 'notice_given' as const };
	}
);

/** Withdraw the pending notice of the notice deposit `cancelNotice.for(accountId)`. */
export const cancelNotice = form('unchecked', async (data: { id: string }) => {
	await attempt(() => investments().cancelNotice({ accountId: field(data, 'id') }));
	return { done: 'notice_cancelled' as const };
});
