import { fail } from '@sveltejs/kit';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { AccountKind } from 'app-protobuf/bookkeeping/api/common';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { InstitutionServiceDefinition } from 'app-protobuf/bookkeeping/api/institution';
import type { FormError } from '#lib/form-error.js';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { accountsOf, institutionsOf } from '#lib/server/books.js';
import { attempt, field, invalid, required } from '#lib/server/calls.js';
import { currencies, exponentIn, updateAccount } from '#lib/server/forms.js';
import { currencyView, valueOf } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The member's accounts and institutions, or with everyone's books
 * everyone's; archived accounts too.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { all } = await parent();
	const [accounts, institutions, { currencies }] = await Promise.all([
		accountsOf(locals, { all, includeArchived: true }),
		institutionsOf(locals, all),
		required(locals.grpc.api(CurrencyServiceDefinition).listCurrencies({}))
	]);
	return { accounts, institutions, currencies: currencies.map(currencyView) };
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
				note: field(data, 'note'),
				institutionId: field(data, 'institution') || undefined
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
	},

	/** Add an institution; `owner` (a username) adds it for another member. */
	createInstitution: async ({ locals, request }) => {
		const data = await request.formData();
		const name = field(data, 'name').trim();
		const owner = field(data, 'owner').trim();
		if (name === '') return invalid();
		return attempt(async () => {
			await locals.grpc.api(InstitutionServiceDefinition).createInstitution({ ownerUsername: owner || undefined, name });
			return { done: 'institution_created' as const };
		});
	},

	renameInstitution: async ({ locals, request }) => {
		const data = await request.formData();
		const name = field(data, 'name').trim();
		if (name === '') return invalid();
		return attempt(async () => {
			await locals.grpc.api(InstitutionServiceDefinition).updateInstitution({ id: field(data, 'id'), name });
			return { done: 'institution_updated' as const };
		});
	},

	/** Delete an institution; its accounts stay, at no institution. */
	deleteInstitution: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		const result = await attempt(async () => {
			await locals.grpc.api(InstitutionServiceDefinition).deleteInstitution({ id });
			return { done: 'institution_deleted' as const };
		});
		// Here a conflict is not the institution's name: one of its accounts
		// would share its name with an account that is at no institution.
		if ('status' in result && result.data.error === 'conflict') {
			return fail<FormError>(409, { error: 'institution_clash' });
		}
		return result;
	}
} satisfies Actions;
