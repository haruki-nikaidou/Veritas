import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { AccountKind, TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { InstitutionServiceDefinition } from 'app-protobuf/bookkeeping/api/institution';
import { InvestmentServiceDefinition } from 'app-protobuf/bookkeeping/api/investment';
import { TransactionServiceDefinition } from 'app-protobuf/bookkeeping/api/transaction';
import { ClientError, Status } from 'grpc-client';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { accountsOf, institutionsOf, reference } from '#lib/server/books.js';
import { attempt, refused, required } from '#lib/server/calls.js';
import { badValue, checked, field, refuse } from '#lib/server/form.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { accountView, currencyView, investmentView, transactionView, valueOf } from '#lib/server/views.js';

/**
 * The member's accounts and institutions, or with everyone's books (`all`)
 * everyone's; archived accounts too.
 */
export const accountList = query('unchecked', async (arg: { all: boolean }) => {
	const all = arg?.all;
	if (typeof all !== 'boolean') error(400, 'Bad request');
	const { locals } = getRequestEvent();
	const [accounts, institutions, { currencies }] = await Promise.all([
		accountsOf(locals, { all, includeArchived: true }),
		institutionsOf(locals, all),
		required(locals.grpc.api(CurrencyServiceDefinition).listCurrencies({}))
	]);
	return { accounts, institutions, currencies: currencies.map(currencyView) };
});

/**
 * An account within reach, its transactions (`page`: the next page's
 * token), its owner's other accounts and institutions, and its terms when
 * it is an investment. `all`: the member holds spend control, so others'
 * accounts are within reach.
 */
export const accountDetail = query('unchecked', async (arg: { id: string; all: boolean; page: string }) => {
	const { id, all, page } = arg ?? {};
	if (typeof id !== 'string' || typeof all !== 'boolean' || typeof page !== 'string') error(400, 'Bad request');
	const { locals } = getRequestEvent();
	const account = accountView(await required(locals.grpc.api(AccountServiceDefinition).getAccount({ id })));
	const [list, accounts, institutions, { investment }, books] = await Promise.all([
		required(
			locals.grpc.api(TransactionServiceDefinition).listTransactions({
				all,
				accountId: account.id,
				kind: TransactionKind.UNSPECIFIED,
				page: { pageSize: 50, pageToken: page }
			})
		),
		accountsOf(locals, { all, includeArchived: true }),
		institutionsOf(locals, all),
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
});

const accounts = () => getRequestEvent().locals.grpc.api(AccountServiceDefinition);
const institutions = () => getRequestEvent().locals.grpc.api(InstitutionServiceDefinition);

/** An account's opening balance as entered, in the minor unit of `currency`; empty is 0. */
async function openingOf(data: { opening_balance: string }, currency: string): Promise<bigint> {
	const opening = field(data, 'opening_balance').trim();
	if (opening === '') return 0n;
	const minor = parseAmount(opening, exponentIn(await currencies(getRequestEvent().locals), currency), true);
	return minor === null ? badValue(m.error_amount()) : BigInt(minor);
}

/** Open an account; `owner` (a username) opens it for another member. */
export const createAccount = form(
	'unchecked',
	async (data: {
		kind: string;
		name: string;
		currency: string;
		owner: string;
		opening_balance: string;
		note: string;
		institution: string;
	}) => {
		const kind = valueOf(AccountKind, field(data, 'kind'));
		const name = field(data, 'name').trim();
		const currency = field(data, 'currency');
		const owner = field(data, 'owner').trim();
		if (kind === null || name === '' || currency === '') badValue();
		await attempt(async () =>
			accounts().createAccount({
				ownerUsername: owner || undefined,
				name,
				kind,
				currency,
				openingBalance: await openingOf(data, currency),
				note: field(data, 'note'),
				institutionId: field(data, 'institution') || undefined
			})
		);
		return { done: 'account_created' as const };
	}
);

/**
 * Change the account `updateAccount.for(id)` to what the form says.
 * `institution` replaces the account's: empty moves the account to no
 * institution.
 */
export const updateAccount = form(
	'unchecked',
	async (data: {
		id: string;
		name: string;
		kind: string;
		opening_balance: string;
		note: string;
		institution: string;
		archived: boolean;
	}) => {
		const id = field(data, 'id');
		const kind = valueOf(AccountKind, field(data, 'kind'));
		const name = field(data, 'name').trim();
		if (id === '' || kind === null || name === '') badValue();
		await attempt(async () => {
			const account = await accounts().getAccount({ id });
			await accounts().updateAccount({
				id,
				name,
				kind,
				openingBalance: await openingOf(data, account.currency),
				note: field(data, 'note'),
				institutionId: field(data, 'institution') || undefined,
				archived: checked(data, 'archived')
			});
		});
		return { done: 'account_updated' as const };
	}
);

/** Archive the account `archiveAccount.for(id)` (`archived=true`) or bring it back; nothing else changes. */
export const archiveAccount = form('unchecked', async (data: { id: string; archived: string }) => {
	const id = field(data, 'id');
	await attempt(async () => {
		const account = await accounts().getAccount({ id });
		await accounts().updateAccount({
			id,
			name: account.name,
			kind: account.kind,
			openingBalance: account.openingBalance,
			note: account.note,
			institutionId: account.institutionId,
			archived: field(data, 'archived') === 'true'
		});
	});
	return { done: 'account_updated' as const };
});

/** Delete the account `deleteAccount.for(id)` and go back to the list. */
export const deleteAccount = form('unchecked', async (data: { id: string }) => {
	await attempt(() => accounts().deleteAccount({ id: field(data, 'id') }));
	redirect(303, '/accounts');
});

/** Add an institution; `owner` (a username) adds it for another member. */
export const createInstitution = form('unchecked', async (data: { name: string; owner: string }) => {
	const name = field(data, 'name').trim();
	const owner = field(data, 'owner').trim();
	if (name === '') badValue();
	await attempt(() => institutions().createInstitution({ ownerUsername: owner || undefined, name }));
	return { done: 'institution_created' as const };
});

/** Rename the institution `renameInstitution.for(id)`. */
export const renameInstitution = form('unchecked', async (data: { id: string; name: string }) => {
	const name = field(data, 'name').trim();
	if (name === '') badValue();
	await attempt(() => institutions().updateInstitution({ id: field(data, 'id'), name }));
	return { done: 'institution_updated' as const };
});

/** Delete the institution `deleteInstitution.for(id)`; its accounts stay, at no institution. */
export const deleteInstitution = form('unchecked', async (data: { id: string }) => {
	try {
		await institutions().deleteInstitution({ id: field(data, 'id') });
	} catch (e) {
		// Here a conflict is not the institution's name: one of its accounts
		// would share its name with an account that is at no institution.
		if (e instanceof ClientError && e.code === Status.ALREADY_EXISTS) refuse({ error: 'institution_clash' });
		refused(e);
	}
	return { done: 'institution_deleted' as const };
});
