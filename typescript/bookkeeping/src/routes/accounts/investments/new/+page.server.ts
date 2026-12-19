import { redirect } from '@sveltejs/kit';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { InvestmentKind, InvestmentServiceDefinition } from 'app-protobuf/bookkeeping/api/investment';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { accountsOf, institutionsOf, reference } from '#lib/server/books.js';
import { attempt, field, invalid } from '#lib/server/calls.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { termsOf } from '#lib/server/investments.js';
import { valueOf } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * What a new investment is made of: the member's own accounts in use and
 * institutions, whatever the switch says, since an investment is its
 * funding account's owner's, else the member's.
 */
export const load: PageServerLoad = async ({ locals }) => {
	const [accounts, institutions, books] = await Promise.all([
		accountsOf(locals, {}),
		institutionsOf(locals, false),
		reference(locals)
	]);
	return { accounts, institutions, ...books };
};

export const actions = {
	/**
	 * Open the investment and go to its account. The principal is in the
	 * funding account's currency (`funding_account`), else in `currency`.
	 */
	default: async ({ locals, request }) => {
		const data = await request.formData();
		const kind = valueOf(InvestmentKind, field(data, 'kind'));
		const name = field(data, 'name').trim();
		const fundingAccountId = field(data, 'funding_account');
		if (kind === null || name === '') return invalid();
		const terms = termsOf(data, kind);
		if ('status' in terms) return terms;
		const result = await attempt(async () => {
			const [funding, known] = await Promise.all([
				fundingAccountId === '' ? null : locals.grpc.api(AccountServiceDefinition).getAccount({ id: fundingAccountId }),
				currencies(locals)
			]);
			const currency = funding?.currency ?? field(data, 'currency');
			if (currency === '') return invalid();
			const principal = parseAmount(field(data, 'principal'), exponentIn(known, currency));
			if (principal === null) return invalid(m.error_amount());
			return locals.grpc.api(InvestmentServiceDefinition).createInvestment({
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
		if ('status' in result) return result;
		redirect(303, `/accounts/${result.accountId}`);
	}
} satisfies Actions;
