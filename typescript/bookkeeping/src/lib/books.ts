/**
 * The books as the pages see them: plain data the server load functions
 * make of the `bookkeeping` RPCs' messages (`#lib/server/views.js`).
 * Amounts are integers in the minor unit of their currency.
 */

/** What the signed-in member may do beyond keeping their own books. */
export type Can = { control: boolean };

export type TransactionKind = 'expense' | 'income' | 'transfer';
export type CategoryKind = 'expense' | 'income';
export type AccountKind = 'cash' | 'bank' | 'credit_card' | 'e_money' | 'investment' | 'other';
export type RecurringKind = 'bill' | 'subscription';
export type IntervalUnit = 'day' | 'week' | 'month' | 'year';

export const ACCOUNT_KINDS: AccountKind[] = ['cash', 'bank', 'credit_card', 'e_money', 'investment', 'other'];
export const INTERVAL_UNITS: IntervalUnit[] = ['day', 'week', 'month', 'year'];

export interface CurrencyView {
	code: string;
	exponent: number;
	/** One unit in base-currency units, a decimal string. */
	rate: string;
	isBase: boolean;
}

export interface CategoryView {
	id: string;
	kind: CategoryKind;
	parentId: string | null;
	name: string;
	/** Iconify `prefix:name`. */
	icon: string;
}

export interface AccountView {
	id: string;
	ownerId: string;
	ownerName: string;
	name: string;
	kind: AccountKind;
	currency: string;
	openingBalance: number;
	balance: number;
	/** `balance` in the base currency's minor unit. */
	baseBalance: number;
	note: string;
	archived: boolean;
}

export interface TransactionView {
	id: string;
	ownerId: string;
	ownerName: string;
	/** `null`: someone else's public transaction. */
	accountId: string | null;
	kind: TransactionKind;
	amount: number;
	currency: string;
	transferAccountId: string | null;
	transferAmount: number | null;
	transferCurrency: string | null;
	categoryId: string | null;
	occurredOn: string;
	payee: string;
	note: string;
	public: boolean;
	recurringPaymentId: string | null;
	editable: boolean;
}

export interface RecurringView {
	id: string;
	ownerId: string;
	ownerName: string;
	/** `null`: someone else's public payment. */
	accountId: string | null;
	kind: RecurringKind;
	name: string;
	platform: string | null;
	/** `null`: varies. */
	amount: number | null;
	currency: string;
	transferAccountId: string | null;
	categoryId: string | null;
	public: boolean;
	autoRecord: boolean;
	intervalUnit: IntervalUnit;
	intervalCount: number;
	/** `null`: ended. */
	nextDueOn: string | null;
	endOn: string | null;
	note: string;
	editable: boolean;
}

export interface ShareLinkView {
	id: string;
	token: string;
	accountId: string | null;
	transactionId: string | null;
	/** ISO timestamp; `null`: never. */
	expiresAt: string | null;
	createdAt: string | null;
}

/** A subscription platform of the curated list; `icon` is `null` when no installed set has one. */
export interface Platform {
	key: string;
	name: string;
	icon: string | null;
}

/** The decimal places of `code`'s minor unit. */
export function exponentOf(currencies: CurrencyView[], code: string): number {
	return currencies.find((currency) => currency.code === code)?.exponent ?? 0;
}

/** The icon of a recurring payment: its platform's, else its category's, else a receipt. */
export function paymentIcon(payment: RecurringView, platforms: Platform[], categories: CategoryView[]): string {
	const platform = payment.platform === null ? undefined : platforms.find((p) => p.key === payment.platform);
	if (platform?.icon) return platform.icon;
	const category = categories.find((c) => c.id === payment.categoryId);
	return category?.icon ?? 'tabler:receipt';
}

/** The categories of `kind` for a select, each child after its parent as `Parent / Child`. */
export function categoryItems(categories: CategoryView[], kind: CategoryKind): { value: string; label: string }[] {
	const items: { value: string; label: string }[] = [];
	for (const parent of categories) {
		if (parent.kind !== kind || parent.parentId !== null) continue;
		items.push({ value: parent.id, label: parent.name });
		for (const child of categories) {
			if (child.parentId === parent.id) items.push({ value: child.id, label: `${parent.name} / ${child.name}` });
		}
	}
	return items;
}
