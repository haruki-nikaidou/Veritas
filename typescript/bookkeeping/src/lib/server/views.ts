/**
 * The `bookkeeping` RPCs' messages as plain data for the pages: `bigint`s
 * become numbers, enums lowercase names, timestamps ISO strings.
 */
import type { Category } from 'app-protobuf/bookkeeping/api/category';
import { AccountKind, CategoryKind, TransactionKind, type Account, type Transaction } from 'app-protobuf/bookkeeping/api/common';
import type { Currency } from 'app-protobuf/bookkeeping/api/currency';
import type { Institution } from 'app-protobuf/bookkeeping/api/institution';
import { InvestmentKind, type Investment } from 'app-protobuf/bookkeeping/api/investment';
import { IntervalUnit, RecurringKind, type RecurringPayment } from 'app-protobuf/bookkeeping/api/recurring';
import type { ShareLink } from 'app-protobuf/bookkeeping/api/share';
import type {
	AccountView,
	CategoryView,
	CurrencyView,
	InstitutionView,
	InvestmentView,
	RecurringView,
	ShareLinkView,
	TransactionView
} from '#lib/books.js';

/** The lowercase name of an enum value: `TransactionKind.EXPENSE` → `'expense'`. */
export function nameOf<T extends string>(values: object, value: number): T {
	return String((values as Record<number, string>)[value] ?? 'unspecified').toLowerCase() as T;
}

/** The enum value a lowercase name stands for; `null` for an unknown or unspecified one. */
export function valueOf(values: object, name: string): number | null {
	const value = (values as Record<string, unknown>)[name.toUpperCase()];
	return typeof value === 'number' && value > 0 ? value : null;
}

const numberOrNull = (value: bigint | undefined) => (value === undefined ? null : Number(value));

export function currencyView(currency: Currency): CurrencyView {
	return { code: currency.code, exponent: currency.exponent, rate: currency.rate, isBase: currency.isBase };
}

export function categoryView(category: Category): CategoryView {
	return {
		id: category.id,
		kind: nameOf(CategoryKind, category.kind),
		parentId: category.parentId ?? null,
		name: category.name,
		icon: category.icon
	};
}

export function accountView(account: Account): AccountView {
	return {
		id: account.id,
		ownerId: account.ownerId,
		ownerName: account.ownerName,
		name: account.name,
		kind: nameOf(AccountKind, account.kind),
		currency: account.currency,
		institutionId: account.institutionId ?? null,
		institutionName: account.institutionName ?? null,
		openingBalance: Number(account.openingBalance),
		balance: Number(account.balance),
		baseBalance: Number(account.baseBalance),
		note: account.note,
		archived: account.archived
	};
}

export function institutionView(institution: Institution): InstitutionView {
	return {
		id: institution.id,
		ownerId: institution.ownerId,
		ownerName: institution.ownerName,
		name: institution.name
	};
}

export function investmentView(investment: Investment): InvestmentView {
	return {
		accountId: investment.accountId,
		ownerId: investment.ownerId,
		ownerName: investment.ownerName,
		name: investment.name,
		institutionId: investment.institutionId ?? null,
		institutionName: investment.institutionName ?? null,
		currency: investment.currency,
		balance: Number(investment.balance),
		kind: nameOf(InvestmentKind, investment.kind),
		rate: investment.rate,
		openedOn: investment.openedOn,
		payoutOn: investment.payoutOn ?? null,
		payoutAmount: numberOrNull(investment.payoutAmount),
		minHoldDays: investment.minHoldDays,
		noticeDays: investment.noticeDays,
		payoutAccountId: investment.payoutAccountId ?? null,
		categoryId: investment.categoryId ?? null,
		autoRecord: investment.autoRecord,
		closedOn: investment.closedOn ?? null,
		accruedInterest: Number(investment.accruedInterest),
		payoutInterest: numberOrNull(investment.payoutInterest)
	};
}

export function transactionView(transaction: Transaction): TransactionView {
	return {
		id: transaction.id,
		ownerId: transaction.ownerId,
		ownerName: transaction.ownerName,
		accountId: transaction.accountId ?? null,
		kind: nameOf(TransactionKind, transaction.kind),
		amount: Number(transaction.amount),
		currency: transaction.currency,
		transferAccountId: transaction.transferAccountId ?? null,
		transferAmount: numberOrNull(transaction.transferAmount),
		transferCurrency: transaction.transferCurrency ?? null,
		categoryId: transaction.categoryId ?? null,
		occurredOn: transaction.occurredOn,
		payee: transaction.payee,
		note: transaction.note,
		public: transaction.public,
		recurringPaymentId: transaction.recurringPaymentId ?? null,
		editable: transaction.editable
	};
}

export function recurringView(payment: RecurringPayment): RecurringView {
	return {
		id: payment.id,
		ownerId: payment.ownerId,
		ownerName: payment.ownerName,
		accountId: payment.accountId ?? null,
		kind: nameOf(RecurringKind, payment.kind),
		name: payment.name,
		platform: payment.platform ?? null,
		amount: numberOrNull(payment.amount),
		currency: payment.currency,
		transferAccountId: payment.transferAccountId ?? null,
		categoryId: payment.categoryId ?? null,
		public: payment.public,
		autoRecord: payment.autoRecord,
		intervalUnit: nameOf(IntervalUnit, payment.intervalUnit),
		intervalCount: payment.intervalCount,
		nextDueOn: payment.nextDueOn ?? null,
		endOn: payment.endOn ?? null,
		note: payment.note,
		editable: payment.editable
	};
}

export function shareLinkView(link: ShareLink): ShareLinkView {
	return {
		id: link.id,
		token: link.token,
		accountId: link.accountId ?? null,
		transactionId: link.transactionId ?? null,
		expiresAt: link.expiresAt?.toISOString() ?? null,
		createdAt: link.createdAt?.toISOString() ?? null
	};
}
