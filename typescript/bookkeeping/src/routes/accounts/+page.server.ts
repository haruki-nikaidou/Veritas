import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { AccountKind } from 'app-protobuf/bookkeeping/api/common';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { accountsOf } from '#lib/server/books.js';
import { attempt, field, invalid, required } from '#lib/server/calls.js';
import { currencies, exponentIn, updateAccount } from '#lib/server/forms.js';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { currencyView, valueOf } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/** The member's accounts, or with everyone's books everyone's; archived ones too. */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { all } = await parent();
	const [accounts, { currencies }] = await Promise.all([
		accountsOf(locals, { all, includeArchived: true }),
		required(locals.grpc.api(CurrencyServiceDefinition).listCurrencies({}))
	]);
	return { accounts, currencies: currencies.map(currencyView) };
};

export const actions = {
	/** Open an account; `owner` (a username) opens it for another member. */
	create: async ({ locals, request }) => {
		const data = await request.formData();
		const kind = valueOf(AccountKind, field(data, 'kind'));
		const name = field(data, 'name').trim();
		const currency = field(data, 'currency');
		const owner = field(data, 'owner').trim();
		if (kind === null || name === '' || currency === '') return invalid();
		return attempt(async () => {
			const opening = field(data, 'opening_balance').trim();
			const openingBalance = opening === '' ? 0 : parseAmount(opening, exponentIn(await currencies(locals), currency), true);
			if (openingBalance === null) return invalid(m.error_amount());
			await locals.grpc.api(AccountServiceDefinition).createAccount({
				ownerUsername: owner || undefined,
				name,
				kind,
				currency,
				openingBalance: BigInt(openingBalance),
				note: field(data, 'note')
			});
			return { done: 'account_created' as const };
		});
	},

	update: async ({ locals, request }) => updateAccount(locals, await request.formData()),

	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(AccountServiceDefinition).deleteAccount({ id });
			return { done: 'account_deleted' as const };
		});
	}
} satisfies Actions;
