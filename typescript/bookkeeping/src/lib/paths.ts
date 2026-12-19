import { resolve } from '$app/paths';
import type { RecurringKind } from '#lib/books.js';

/** The page of the recurring payments of `kind`, whose form actions every page posts to. */
export function paymentsPath(kind: RecurringKind): string {
	return resolve(kind === 'bill' ? '/scheduled/bills' : '/scheduled/subscriptions');
}
