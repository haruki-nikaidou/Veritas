import { resolve } from '$app/paths';
import type { RecurringKind } from '#lib/books.js';

/** The page of the recurring payments of `kind`, whose form actions every page posts to. */
export function paymentsPath(kind: RecurringKind): string {
	return resolve(kind === 'bill' ? '/scheduled/bills' : '/scheduled/subscriptions');
}

/** The page that adds a recurring payment of `kind`, or with `id` edits that one. */
export function paymentFormPath(kind: RecurringKind, id?: string): string {
	if (kind === 'bill') {
		return id === undefined ? resolve('/scheduled/bills/new') : resolve('/scheduled/bills/[id]', { id });
	}
	return id === undefined
		? resolve('/scheduled/subscriptions/new')
		: resolve('/scheduled/subscriptions/[id]', { id });
}
