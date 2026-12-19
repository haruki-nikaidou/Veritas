/** Form parsing of recurring payments: bills and subscriptions. */
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import { IntervalUnit, RecurringKind, type RecurringPaymentInput } from 'app-protobuf/bookkeeping/api/recurring';
import type { RecurringKind as RecurringKindName } from '#lib/books.js';
import { m } from '#lib/paraglide/messages.js';
import { parseAmount } from '#lib/money.js';
import { isDay } from '#lib/server/dates.js';
import { badValue, checked, field } from '#lib/server/form.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { PLATFORMS } from '#lib/server/platforms.js';
import { valueOf } from '#lib/server/views.js';

/** The fields of a recurring payment's form (`recurring-form.svelte`). */
export type PaymentFields = {
	platform: string;
	name: string;
	account: string;
	varies: boolean;
	amount: string;
	transfer_account: string;
	category: string;
	public: boolean;
	auto_record: boolean;
	interval_count: string;
	interval_unit: string;
	next_due_on: string;
	end_on: string;
	note: string;
};

/** The kind `name` names, `bill` or `subscription`; the form is refused for anything else. */
export function paymentKindOf(name: string): RecurringKindName {
	return name === 'bill' || name === 'subscription' ? name : badValue();
}

/**
 * The payment of `kind` a form describes; `create` requires its next due
 * date. The amount is in the account's currency, so the account is asked
 * for it: call it inside `attempt`.
 */
export async function paymentInputOf(
	locals: App.Locals,
	data: PaymentFields,
	kindName: RecurringKindName,
	create: boolean
): Promise<RecurringPaymentInput> {
	const kind = kindName === 'bill' ? RecurringKind.BILL : RecurringKind.SUBSCRIPTION;
	const intervalUnit = valueOf(IntervalUnit, field(data, 'interval_unit'));
	const intervalCount = Number(field(data, 'interval_count'));
	const accountId = field(data, 'account');
	const name = field(data, 'name').trim();
	const platform = kind === RecurringKind.SUBSCRIPTION ? field(data, 'platform') : '';
	const nextDueOn = field(data, 'next_due_on');
	const endOn = field(data, 'end_on');
	if (
		intervalUnit === null ||
		!Number.isInteger(intervalCount) ||
		intervalCount < 1 ||
		intervalCount > 366 ||
		accountId === '' ||
		name === '' ||
		(platform !== '' && !PLATFORMS.some((p) => p.key === platform)) ||
		(nextDueOn === '' ? create : !isDay(nextDueOn)) ||
		(endOn !== '' && !isDay(endOn))
	) {
		badValue();
	}

	let amount: number | null = null;
	if (!checked(data, 'varies')) {
		const [account, known] = await Promise.all([
			locals.grpc.api(AccountServiceDefinition).getAccount({ id: accountId }),
			currencies(locals)
		]);
		amount = parseAmount(field(data, 'amount'), exponentIn(known, account.currency));
		if (amount === null) badValue(m.error_amount());
	}
	const target = field(data, 'transfer_account');
	const category = field(data, 'category');
	return {
		accountId,
		kind,
		name,
		platform: platform || undefined,
		amount: amount === null ? undefined : BigInt(amount),
		transferAccountId: target || undefined,
		categoryId: target === '' && category !== '' ? category : undefined,
		public: target === '' && checked(data, 'public'),
		autoRecord: amount !== null && checked(data, 'auto_record'),
		intervalUnit,
		intervalCount,
		nextDueOn: nextDueOn || undefined,
		endOn: endOn || undefined,
		note: field(data, 'note')
	};
}
