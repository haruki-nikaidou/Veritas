/** Loads several pages share. */
import { AccountServiceDefinition, type ListAccountsRequest } from 'app-protobuf/bookkeeping/api/account';
import { CategoryServiceDefinition } from 'app-protobuf/bookkeeping/api/category';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import type { AccountView, CategoryView, CurrencyView } from '#lib/books.js';
import { required } from '#lib/server/calls.js';
import { accountView, categoryView, currencyView } from '#lib/server/views.js';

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
