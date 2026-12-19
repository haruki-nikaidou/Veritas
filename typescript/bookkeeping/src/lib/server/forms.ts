/** Form actions and form parsing several pages share. */
import type { ActionFailure } from '@sveltejs/kit';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { AccountKind, TransactionKind } from 'app-protobuf/bookkeeping/api/common';
import { CurrencyServiceDefinition, type Currency } from 'app-protobuf/bookkeeping/api/currency';
import { ShareServiceDefinition } from 'app-protobuf/bookkeeping/api/share';
import type { TransactionInput } from 'app-protobuf/bookkeeping/api/transaction';
import type { FormError } from '#lib/form-error.js';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { attempt, field, invalid } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { valueOf } from '#lib/server/views.js';

type FormEvent = { locals: App.Locals; request: Request };

/** The decimal places of `code`'s minor unit among `currencies`. */
export function exponentIn(currencies: Currency[], code: string): number {
	return currencies.find((currency) => currency.code === code)?.exponent ?? 0;
}

/** Every currency, for the exponents of entered amounts. */
export async function currencies(locals: App.Locals): Promise<Currency[]> {
	return (await locals.grpc.api(CurrencyServiceDefinition).listCurrencies({})).currencies;
}

/**
 * The transaction a form describes. Amounts are entered in their account's
 * currency, so the accounts are asked for theirs; call it inside
 * {@link attempt}.
 */
export async function transactionInputOf(
	locals: App.Locals,
	data: FormData
): Promise<TransactionInput | ActionFailure<FormError>> {
	const kind = valueOf(TransactionKind, field(data, 'kind'));
	const transfer = kind === TransactionKind.TRANSFER;
	const accountId = field(data, 'account');
	const targetId = transfer ? field(data, 'transfer_account') : '';
	const occurredOn = field(data, 'occurred_on');
	if (kind === null || accountId === '' || (transfer && targetId === '') || !isDay(occurredOn)) return invalid();

	const accounts = locals.grpc.api(AccountServiceDefinition);
	const [account, target, known] = await Promise.all([
		accounts.getAccount({ id: accountId }),
		transfer ? accounts.getAccount({ id: targetId }) : null,
		currencies(locals)
	]);
	const amount = parseAmount(field(data, 'amount'), exponentIn(known, account.currency));
	if (amount === null) return invalid(m.error_amount());
	let transferAmount: number | null = null;
	if (target !== null && target.currency !== account.currency) {
		transferAmount = parseAmount(field(data, 'transfer_amount'), exponentIn(known, target.currency));
		if (transferAmount === null) return invalid(m.error_amount());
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
		public: !transfer && field(data, 'public') === 'true'
	};
}

/**
 * Change an account to what the form says (`archived` overrides the form's).
 * `institution` replaces the account's: a form without it moves the account
 * to no institution.
 */
export async function updateAccount(locals: App.Locals, data: FormData, archived?: boolean) {
	const id = field(data, 'id');
	const kind = valueOf(AccountKind, field(data, 'kind'));
	const name = field(data, 'name').trim();
	if (id === '' || kind === null || name === '') return invalid();
	return attempt(async () => {
		const accounts = locals.grpc.api(AccountServiceDefinition);
		const [account, known] = await Promise.all([accounts.getAccount({ id }), currencies(locals)]);
		const opening = field(data, 'opening_balance').trim();
		const openingBalance = opening === '' ? 0 : parseAmount(opening, exponentIn(known, account.currency), true);
		if (openingBalance === null) return invalid(m.error_amount());
		await accounts.updateAccount({
			id,
			name,
			kind,
			openingBalance: BigInt(openingBalance),
			note: field(data, 'note'),
			institutionId: field(data, 'institution') || undefined,
			archived: archived ?? field(data, 'archived') === 'true'
		});
		return { done: 'account_updated' as const };
	});
}

/** How long a new share link lasts, by the form's choice; `undefined`: forever. */
const EXPIRY_DAYS: Partial<Record<string, number>> = { '1': 1, '7': 7, '30': 30 };

/** Share an account (`account_id`) or a transaction (`transaction_id`). */
export async function shareAction({ locals, request }: FormEvent) {
	const data = await request.formData();
	const accountId = field(data, 'account_id');
	const transactionId = field(data, 'transaction_id');
	const expiry = field(data, 'expires');
	const days = EXPIRY_DAYS[expiry];
	if ((accountId === '') === (transactionId === '') || (days === undefined && expiry !== 'never')) return invalid();
	return attempt(async () => {
		await locals.grpc.api(ShareServiceDefinition).createShareLink({
			...(accountId === '' ? { transactionId } : { accountId }),
			expiresAt: days === undefined ? undefined : new Date(Date.now() + days * 86_400_000)
		});
		return { done: 'share_created' as const };
	});
}

/** Revoke the share link `id`. */
export async function revokeShareAction({ locals, request }: FormEvent) {
	const id = field(await request.formData(), 'id');
	return attempt(async () => {
		await locals.grpc.api(ShareServiceDefinition).revokeShareLink({ id });
		return { done: 'share_revoked' as const };
	});
}
