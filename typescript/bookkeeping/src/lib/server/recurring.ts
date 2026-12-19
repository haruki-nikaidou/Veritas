/** The loader and the form actions of the Bills and Subscriptions pages. */
import type { Actions } from '@sveltejs/kit';
import { AccountServiceDefinition } from 'app-protobuf/bookkeeping/api/account';
import {
	IntervalUnit,
	RecurringKind,
	RecurringServiceDefinition,
	type RecurringPaymentInput
} from 'app-protobuf/bookkeeping/api/recurring';
import type { RecurringKind as RecurringKindName } from '#lib/books.js';
import { m } from '#lib/paraglide/messages.js';
import { parseAmount } from '#lib/money.js';
import { accountsOf, reference } from '#lib/server/books.js';
import { attempt, field, invalid, required } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { PLATFORMS } from '#lib/server/platforms.js';
import { recurringView, valueOf } from '#lib/server/views.js';

type LoadEvent = { locals: App.Locals; parent: () => Promise<{ all: boolean }> };

/** The member's recurring payments of `kind`, or with everyone's books everyone's. */
export async function loadPayments({ locals, parent }: LoadEvent, kind: RecurringKindName) {
	const { all } = await parent();
	const [{ payments }, accounts, books] = await Promise.all([
		required(locals.grpc.api(RecurringServiceDefinition).listRecurringPayments({ all })),
		accountsOf(locals, { all }),
		reference(locals)
	]);
	return { payments: payments.map(recurringView).filter((p) => p.kind === kind), accounts, ...books };
}

/**
 * The payment a form describes; `create` requires its next due date. The
 * amount is in the account's currency, so the account is asked for it.
 */
async function inputOf(locals: App.Locals, data: FormData, create: boolean) {
	const kind = valueOf(RecurringKind, field(data, 'kind'));
	const intervalUnit = valueOf(IntervalUnit, field(data, 'interval_unit'));
	const intervalCount = Number(field(data, 'interval_count'));
	const accountId = field(data, 'account');
	const name = field(data, 'name').trim();
	const platform = kind === RecurringKind.SUBSCRIPTION ? field(data, 'platform') : '';
	const nextDueOn = field(data, 'next_due_on');
	const endOn = field(data, 'end_on');
	if (
		kind === null ||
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
		return invalid();
	}

	let amount: number | null = null;
	if (field(data, 'varies') !== 'true') {
		const [account, known] = await Promise.all([
			locals.grpc.api(AccountServiceDefinition).getAccount({ id: accountId }),
			currencies(locals)
		]);
		amount = parseAmount(field(data, 'amount'), exponentIn(known, account.currency));
		if (amount === null) return invalid(m.error_amount());
	}
	const target = field(data, 'transfer_account');
	const category = field(data, 'category');
	const payment: RecurringPaymentInput = {
		accountId,
		kind,
		name,
		platform: platform || undefined,
		amount: amount === null ? undefined : BigInt(amount),
		transferAccountId: target || undefined,
		categoryId: target === '' && category !== '' ? category : undefined,
		public: target === '' && field(data, 'public') === 'true',
		autoRecord: amount !== null && field(data, 'auto_record') === 'true',
		intervalUnit,
		intervalCount,
		nextDueOn: nextDueOn || undefined,
		endOn: endOn || undefined,
		note: field(data, 'note')
	};
	return payment;
}

/** The actions of a page of recurring payments; they take a payment of either kind. */
export const recurringActions = {
	create: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			const payment = await inputOf(locals, data, true);
			if ('status' in payment) return payment;
			await locals.grpc.api(RecurringServiceDefinition).createRecurringPayment({ payment });
			return { done: 'payment_created' as const };
		});
	},

	update: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			const payment = await inputOf(locals, data, false);
			if ('status' in payment) return payment;
			await locals.grpc
				.api(RecurringServiceDefinition)
				.updateRecurringPayment({ id: field(data, 'id'), payment });
			return { done: 'payment_updated' as const };
		});
	},

	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(RecurringServiceDefinition).deleteRecurringPayment({ id });
			return { done: 'payment_deleted' as const };
		});
	},

	/** Record the occurrence due on `due_on`; `amount` is in `currency`, the payment's. */
	record: async ({ locals, request }) => {
		const data = await request.formData();
		const dueOn = field(data, 'due_on');
		const occurredOn = field(data, 'occurred_on');
		if (!isDay(dueOn) || !isDay(occurredOn)) return invalid();
		return attempt(async () => {
			const amount = parseAmount(field(data, 'amount'), exponentIn(await currencies(locals), field(data, 'currency')));
			if (amount === null) return invalid(m.error_amount());
			await locals.grpc
				.api(RecurringServiceDefinition)
				.recordPayment({ id: field(data, 'id'), dueOn, amount: BigInt(amount), occurredOn });
			return { done: 'payment_recorded' as const };
		});
	},

	skip: async ({ locals, request }) => {
		const data = await request.formData();
		const dueOn = field(data, 'due_on');
		if (!isDay(dueOn)) return invalid();
		return attempt(async () => {
			await locals.grpc.api(RecurringServiceDefinition).skipPayment({ id: field(data, 'id'), dueOn });
			return { done: 'payment_skipped' as const };
		});
	}
} satisfies Actions;
