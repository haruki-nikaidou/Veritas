/** Form parsing several forms share. */
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { CurrencyServiceDefinition, type Currency } from 'app-protobuf/bookkeeping/api/currency';
import type { TransactionInput } from 'app-protobuf/bookkeeping/api/transaction';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { isDay } from '#lib/server/dates.js';
import { badValue, checked, field } from '#lib/server/form.js';
import { valueOf } from '#lib/server/views.js';

/** The decimal places of `code`'s minor unit among `currencies`. */
export function exponentIn(currencies: Currency[], code: string): number {
	return currencies.find((currency) => currency.code === code)?.exponent ?? 0;
}

/** Every currency, for the exponents of entered amounts. */
export async function currencies(locals: App.Locals): Promise<Currency[]> {
	return (await locals.grpc.api(CurrencyServiceDefinition).listCurrencies({})).currencies;
}

/** The fields of a transaction's form. */
export type TransactionFields = {
	kind: string;
	account: string;
	transfer_account: string;
	amount: string;
	transfer_amount: string;
	category: string;
	occurred_on: string;
	payee: string;
	note: string;
	public: boolean;
};

/**
 * The transaction a form describes. Amounts are entered in their account's
 * currency, so the accounts are asked for theirs; call it inside
 * `attempt`.
 */
export async function transactionInputOf(locals: App.Locals, data: TransactionFields): Promise<TransactionInput> {
	const kind = valueOf(TransactionKind, field(data, 'kind'));
	const transfer = kind === TransactionKind.TRANSFER;
	const accountId = field(data, 'account');
	const targetId = transfer ? field(data, 'transfer_account') : '';
	const occurredOn = field(data, 'occurred_on');
	if (kind === null || accountId === '' || (transfer && targetId === '') || !isDay(occurredOn)) badValue();

	const accounts = locals.grpc.api(AccountServiceDefinition);
	const [account, target, known] = await Promise.all([
		accounts.getAccount({ id: accountId }),
		transfer ? accounts.getAccount({ id: targetId }) : null,
		currencies(locals)
	]);
	const amount = parseAmount(field(data, 'amount'), exponentIn(known, account.currency));
	if (amount === null) badValue(m.error_amount());
	let transferAmount: number | null = null;
	if (target !== null && target.currency !== account.currency) {
		transferAmount = parseAmount(field(data, 'transfer_amount'), exponentIn(known, target.currency));
		if (transferAmount === null) badValue(m.error_amount());
	}
	const category = field(data, 'category');
	return {
		accountId,
		kind,
		amount: BigInt(amount),
		transferAccountId: transfer ? targetId : undefined,
		transferAmount: transferAmount === null ? undefined : BigInt(transferAmount),
		categoryId: !transfer && category !== '' ? category : undefined,
		occurredOn,
		payee: field(data, 'payee').trim(),
		note: field(data, 'note'),
		public: !transfer && checked(data, 'public')
	};
}
