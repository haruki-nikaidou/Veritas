import type { AccountKind, InvestmentKind } from '#lib/books.js';
import { m } from '#lib/paraglide/messages.js';

const ACCOUNT_KIND_LABELS: Record<AccountKind, () => string> = {
	cash: m.account_kind_cash,
	bank: m.account_kind_bank,
	credit_card: m.account_kind_credit_card,
	e_money: m.account_kind_e_money,
	investment: m.account_kind_investment,
	other: m.account_kind_other
};

/** What an account kind is called. */
export function accountKindLabel(kind: AccountKind): string {
	return ACCOUNT_KIND_LABELS[kind]();
}

const INVESTMENT_KIND_LABELS: Record<InvestmentKind, () => string> = {
	term_deposit: m.investment_kind_term_deposit,
	notice_deposit: m.investment_kind_notice_deposit,
	bond: m.investment_kind_bond
};

/** What an investment kind is called. */
export function investmentKindLabel(kind: InvestmentKind): string {
	return INVESTMENT_KIND_LABELS[kind]();
}
