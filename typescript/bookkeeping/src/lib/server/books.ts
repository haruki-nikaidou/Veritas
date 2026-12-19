/** Loads several pages share. */
import { AccountServiceDefinition, type ListAccountsRequest } from 'app-protobuf/bookkeeping/api/account';
import { CategoryServiceDefinition } from 'app-protobuf/bookkeeping/api/category';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { InstitutionServiceDefinition } from 'app-protobuf/bookkeeping/api/institution';
import { InvestmentServiceDefinition, type ListInvestmentsRequest } from 'app-protobuf/bookkeeping/api/investment';
import type { AccountView, CategoryView, CurrencyView, InstitutionView, InvestmentView } from '#lib/books.js';
import { required } from '#lib/server/calls.js';
import { accountView, categoryView, currencyView, institutionView, investmentView } from '#lib/server/views.js';

/** Both category trees and every currency: what amounts and categories are shown with. */
export async function reference(
	locals: App.Locals
): Promise<{ categories: CategoryView[]; currencies: CurrencyView[] }> {
	const [{ categories }, { currencies }] = await Promise.all([
		required(locals.grpc.api(CategoryServiceDefinition).listCategories({})),
		required(locals.grpc.api(CurrencyServiceDefinition).listCurrencies({}))
	]);
	return { categories: categories.map(categoryView), currencies: currencies.map(currencyView) };
}

/** The accounts `request` asks for. */
export async function accountsOf(locals: App.Locals, request: Partial<ListAccountsRequest>): Promise<AccountView[]> {
	const { accounts } = await required(locals.grpc.api(AccountServiceDefinition).listAccounts(request));
	return accounts.map(accountView);
}

/** The member's institutions, or with `all` everyone's. */
export async function institutionsOf(locals: App.Locals, all: boolean): Promise<InstitutionView[]> {
	const { institutions } = await required(locals.grpc.api(InstitutionServiceDefinition).listInstitutions({ all }));
	return institutions.map(institutionView);
}

/**
 * The open investments `request` asks for that have a payout date, soonest
 * first: maturities, and the withdrawals of notices.
 */
export async function payoutsOf(locals: App.Locals, request: Partial<ListInvestmentsRequest>): Promise<InvestmentView[]> {
	const { investments } = await required(locals.grpc.api(InvestmentServiceDefinition).listInvestments(request));
	return investments
		.map(investmentView)
		.filter((i) => i.payoutOn !== null && i.closedOn === null)
		.sort((a, b) => (a.payoutOn ?? '').localeCompare(b.payoutOn ?? '') || a.name.localeCompare(b.name));
}
