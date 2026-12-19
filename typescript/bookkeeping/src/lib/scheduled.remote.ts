import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { RecurringServiceDefinition } from 'app-protobuf/bookkeeping/api/recurring';
import type { RecurringKind } from '#lib/books.js';
import { parseAmount } from '#lib/money.js';
import { m } from '#lib/paraglide/messages.js';
import { paymentsPath } from '#lib/paths.js';
import { accountsOf, reference } from '#lib/server/books.js';
import { attempt, required } from '#lib/server/calls.js';
import { isDay } from '#lib/server/dates.js';
import { badValue, field } from '#lib/server/form.js';
import { currencies, exponentIn } from '#lib/server/forms.js';
import { paymentInputOf, paymentKindOf, type PaymentFields } from '#lib/server/recurring.js';
import { recurringView } from '#lib/server/views.js';

/** Whether `kind` names a kind of recurring payment. */
const isKind = (kind: unknown): kind is RecurringKind => kind === 'bill' || kind === 'subscription';

const payments = () => getRequestEvent().locals.grpc.api(RecurringServiceDefinition);

/** The member's recurring payments of `kind`, or with everyone's books (`all`) everyone's. */
export const paymentList = query('unchecked', async (arg: { all: boolean; kind: RecurringKind }) => {
	const { all, kind } = arg ?? {};
	if (typeof all !== 'boolean' || !isKind(kind)) error(400, 'Bad request');
	const [{ payments: listed }, books] = await Promise.all([
		required(payments().listRecurringPayments({ all })),
		reference(getRequestEvent().locals)
	]);
	return { payments: listed.map(recurringView).filter((p) => p.kind === kind), ...books };
});

/**
 * What the form of a recurring payment of `kind` chooses from, and with
 * `id` the payment it edits: one of `kind` within the books shown (`all`),
 * else 404. Archived accounts come too, since the payment may be paid from
 * one.
 */
export const paymentEditor = query(
	'unchecked',
	async (arg: { all: boolean; kind: RecurringKind; id?: string | undefined }) => {
		const { all, kind, id } = arg ?? {};
		if (typeof all !== 'boolean' || !isKind(kind) || (id !== undefined && typeof id !== 'string')) {
			error(400, 'Bad request');
		}
		const { locals } = getRequestEvent();
		const [listed, accounts, books] = await Promise.all([
			id === undefined ? null : required(payments().listRecurringPayments({ all })),
			accountsOf(locals, { all, includeArchived: true }),
			reference(locals)
		]);
		const payment =
			listed?.payments.map(recurringView).find((p) => p.id === id && p.kind === kind && p.editable) ?? null;
		if (listed !== null && payment === null) error(404, m.error_not_found());
		return { payment, accounts, ...books };
	}
);

/**
 * Add a payment of the kind `createPayment.for(kind)`, then go back to its
 * list. An instance a page has of its own goes with it, and its refusal too.
 */
export const createPayment = form('unchecked', async (data: PaymentFields & { id: string }) => {
	const kind = paymentKindOf(field(data, 'id'));
	await attempt(async () => {
		const payment = await paymentInputOf(getRequestEvent().locals, data, kind, true);
		await payments().createRecurringPayment({ payment });
	});
	redirect(303, paymentsPath(kind));
});

/** Replace the payment `updatePayment.for(id)`, of the form's `kind`, then go back to its list. */
export const updatePayment = form('unchecked', async (data: PaymentFields & { id: string; kind: string }) => {
	const kind = paymentKindOf(field(data, 'kind'));
	await attempt(async () => {
		const payment = await paymentInputOf(getRequestEvent().locals, data, kind, false);
		await payments().updateRecurringPayment({ id: field(data, 'id'), payment });
	});
	redirect(303, paymentsPath(kind));
});

/** Delete the payment `deletePayment.for(id)`, of either kind. */
export const deletePayment = form('unchecked', async (data: { id: string }) => {
	await attempt(() => payments().deleteRecurringPayment({ id: field(data, 'id') }));
	return { done: 'payment_deleted' as const };
});

/**
 * Record the occurrence of the payment `recordPayment.for(id)` due on
 * `due_on`; `amount` is in `currency`, the payment's.
 */
export const recordPayment = form(
	'unchecked',
	async (data: { id: string; due_on: string; currency: string; amount: string; occurred_on: string }) => {
		const dueOn = field(data, 'due_on');
		const occurredOn = field(data, 'occurred_on');
		if (!isDay(dueOn) || !isDay(occurredOn)) badValue();
		await attempt(async () => {
			const amount = parseAmount(
				field(data, 'amount'),
				exponentIn(await currencies(getRequestEvent().locals), field(data, 'currency'))
			);
			if (amount === null) badValue(m.error_amount());
			await payments().recordPayment({ id: field(data, 'id'), dueOn, amount: BigInt(amount), occurredOn });
		});
		return { done: 'payment_recorded' as const };
	}
);

/** Skip the occurrence of the payment `skipPayment.for(id)` due on `due_on`. */
export const skipPayment = form('unchecked', async (data: { id: string; due_on: string }) => {
	const dueOn = field(data, 'due_on');
	if (!isDay(dueOn)) badValue();
	await attempt(() => payments().skipPayment({ id: field(data, 'id'), dueOn }));
	return { done: 'payment_skipped' as const };
});
